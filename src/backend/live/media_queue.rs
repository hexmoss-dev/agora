use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

use thiserror::Error;

use crate::{
    backend::{BackendEvent, flatpak},
    catalog::media::{MAX_ICON_BYTES, MAX_SCREENSHOT_BYTES, MediaCache, MediaError},
    model::{AppEntry, AppId, IconSource, OriginKey},
};

use super::LiveCoordinator;

#[cfg(test)]
mod tests;

#[derive(Debug, Error)]
enum MediaFetchError {
    #[error("no media URLs")]
    Empty,
    #[error("{url}: {source}")]
    Fetch {
        url: String,
        #[source]
        source: MediaError,
    },
}

const MAX_CONCURRENT_MEDIA_DOWNLOADS: usize = 4;
const MAX_QUEUED_MEDIA_DOWNLOADS: usize = 64;
const MAX_CONCURRENT_PERMISSION_FETCHES: usize = 4;
const MAX_QUEUED_PERMISSION_FETCHES: usize = 32;

pub(super) fn start_fetch_media(
    this: &Rc<RefCell<LiveCoordinator>>,
    app_id: AppId,
    screenshot_index: Option<usize>,
    full_resolution: bool,
) {
    {
        let mut state = this.borrow_mut();
        let key = (app_id, screenshot_index, full_resolution);
        if !state.media_in_flight.insert(key.clone()) {
            return;
        }
        if state.media_queue.len() >= MAX_QUEUED_MEDIA_DOWNLOADS
            && let Some(evicted) = state.media_queue.pop_front()
        {
            state.media_in_flight.remove(&evicted);
        }
        state.media_queue.push_back(key);
    }
    pump_media_queue(this);
}

fn pump_media_queue(this: &Rc<RefCell<LiveCoordinator>>) {
    loop {
        let next = {
            let mut state = this.borrow_mut();
            if state.media_active_count >= MAX_CONCURRENT_MEDIA_DOWNLOADS {
                return;
            }
            let Some(key) = state.media_queue.pop_front() else {
                return;
            };
            let (ref app_id, screenshot_index, full_resolution) = key;
            let Some((candidates, limit)) = resolve_media_candidates(
                &state.apps,
                &state.apps_by_id,
                app_id,
                screenshot_index,
                full_resolution,
            ) else {
                state.media_in_flight.remove(&key);
                continue;
            };
            state.media_active_count += 1;
            (key, candidates, limit, state.media.clone())
        };

        let (key, candidates, max_bytes, cache) = next;
        let this_done = Rc::clone(this);
        meridian_loop::spawn(async move {
            let fetched = meridian_loop::off_thread(move || {
                fetch_first_media(&cache, &candidates, max_bytes)
            })
            .await;
            {
                let mut state = this_done.borrow_mut();
                state.media_active_count = state.media_active_count.saturating_sub(1);
                state.media_in_flight.remove(&key);
                let (app_id, screenshot_index, full_resolution) = key;
                match fetched {
                    Ok(Ok((path, used_full))) => {
                        let coord = &mut *state;
                        record_cached_media(
                            &mut coord.apps,
                            &coord.apps_by_id,
                            &app_id,
                            screenshot_index,
                            used_full,
                            &path,
                        );
                        state.emit(BackendEvent::MediaCached {
                            app_id,
                            screenshot_index,
                            full_resolution: used_full,
                            path,
                        });
                    }
                    Ok(Err(error)) => {
                        tracing::debug!(
                            "media fetch failed for {} ({screenshot_index:?}): {error}",
                            app_id
                        );
                        state.emit(BackendEvent::MediaFailed {
                            app_id,
                            screenshot_index,
                            full_resolution,
                        });
                    }
                    Err(_) => {
                        state.emit(BackendEvent::MediaFailed {
                            app_id,
                            screenshot_index,
                            full_resolution,
                        });
                    }
                }
            }
            pump_media_queue(&this_done);
        });
    }
}

pub(super) fn start_fetch_permissions(
    this: &Rc<RefCell<LiveCoordinator>>,
    app_id: AppId,
    origin: OriginKey,
    installed: bool,
) {
    if !matches!(origin, OriginKey::Flatpak { .. }) {
        return;
    }
    {
        let mut state = this.borrow_mut();
        if !installed && !state.network_online {
            state.emit(BackendEvent::PermissionsLoaded {
                app_id,
                origin,
                permissions: None,
            });
            return;
        }
        if !state.permissions_in_flight.insert(origin.clone()) {
            return;
        }
        if state.permissions_queue.len() >= MAX_QUEUED_PERMISSION_FETCHES
            && let Some((_, evicted_origin, _)) = state.permissions_queue.pop_front()
        {
            state.permissions_in_flight.remove(&evicted_origin);
        }
        state
            .permissions_queue
            .push_back((app_id, origin, installed));
    }
    pump_permissions_queue(this);
}

fn pump_permissions_queue(this: &Rc<RefCell<LiveCoordinator>>) {
    loop {
        let next = {
            let mut state = this.borrow_mut();
            if state.permissions_active_count >= MAX_CONCURRENT_PERMISSION_FETCHES {
                return;
            }
            let Some((app_id, origin, installed)) = state.permissions_queue.pop_front() else {
                return;
            };
            if !installed && !state.network_online {
                state.permissions_in_flight.remove(&origin);
                state.emit(BackendEvent::PermissionsLoaded {
                    app_id,
                    origin,
                    permissions: None,
                });
                continue;
            }
            let OriginKey::Flatpak {
                scope,
                ref remote,
                ref ref_name,
            } = origin
            else {
                state.permissions_in_flight.remove(&origin);
                continue;
            };
            state.permissions_active_count += 1;
            (
                app_id,
                origin.clone(),
                scope,
                remote.clone(),
                ref_name.clone(),
                installed,
            )
        };

        let (app_id, origin, scope, remote, ref_name, installed) = next;
        let this_done = Rc::clone(this);
        meridian_loop::spawn(async move {
            let fetched = meridian_loop::off_thread(move || {
                flatpak::fetch_permissions(scope, &remote, &ref_name, installed)
            })
            .await
            .ok()
            .flatten();
            {
                let mut state = this_done.borrow_mut();
                state.permissions_active_count = state.permissions_active_count.saturating_sub(1);
                state.permissions_in_flight.remove(&origin);
                if let Some(perms) = &fetched
                    && let Some(&app_index) = state.apps_by_id.get(&app_id)
                    && let Some(app_arc) = state.apps.get_mut(app_index)
                    && let Some(item) = Arc::make_mut(app_arc)
                        .origins
                        .iter_mut()
                        .find(|item| item.key == origin)
                {
                    item.permissions = Some(perms.clone());
                }
                state.emit(BackendEvent::PermissionsLoaded {
                    app_id,
                    origin,
                    permissions: fetched,
                });
            }
            pump_permissions_queue(&this_done);
        });
    }
}

fn resolve_media_candidates(
    apps: &[Arc<AppEntry>],
    apps_by_id: &std::collections::HashMap<AppId, usize>,
    app_id: &AppId,
    screenshot_index: Option<usize>,
    full_resolution: bool,
) -> Option<(Vec<(String, bool)>, u64)> {
    let &index = apps_by_id.get(app_id)?;
    let app = apps.get(index)?;
    match screenshot_index {
        None => match &app.icon {
            IconSource::RemoteUrl(url) => Some((vec![(url.clone(), false)], MAX_ICON_BYTES)),
            _ => None,
        },
        Some(index) => {
            let shot = app.screenshots.get(index)?;
            let mut urls = Vec::with_capacity(2);
            if full_resolution {
                urls.push((shot.full_url.clone(), true));
            } else {
                if let Some(thumb) = &shot.thumbnail_url
                    && thumb != &shot.full_url
                {
                    urls.push((thumb.clone(), false));
                }
                urls.push((shot.full_url.clone(), true));
            }
            Some((urls, MAX_SCREENSHOT_BYTES))
        }
    }
}

fn record_cached_media(
    apps: &mut [Arc<AppEntry>],
    apps_by_id: &std::collections::HashMap<AppId, usize>,
    app_id: &AppId,
    screenshot_index: Option<usize>,
    used_full: bool,
    path: &std::path::Path,
) {
    let Some(&index) = apps_by_id.get(app_id) else {
        return;
    };
    let Some(app_arc) = apps.get_mut(index) else {
        return;
    };
    let app = Arc::make_mut(app_arc);
    match screenshot_index {
        None => app.icon = IconSource::LocalFile(path.to_path_buf()),
        Some(index) => {
            if let Some(shot) = app.screenshots.get_mut(index) {
                shot.load_failed = false;
                if used_full {
                    shot.cached_full = Some(path.to_path_buf());
                } else {
                    shot.cached_thumbnail = Some(path.to_path_buf());
                }
            }
        }
    }
}

fn fetch_first_media(
    cache: &MediaCache,
    candidates: &[(String, bool)],
    max_bytes: u64,
) -> Result<(PathBuf, bool), MediaFetchError> {
    let mut last_error = MediaFetchError::Empty;
    for (url, used_full) in candidates {
        match cache.fetch(url, max_bytes) {
            Ok(path) => return Ok((path, *used_full)),
            Err(source) => {
                last_error = MediaFetchError::Fetch {
                    url: url.clone(),
                    source,
                };
            }
        }
    }
    Err(last_error)
}
