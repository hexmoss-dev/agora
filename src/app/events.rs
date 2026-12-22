use std::{collections::HashMap, path::PathBuf, sync::Arc};

use crate::{
    backend::{BackendCommand, BackendEvent, CatalogSnapshot},
    model::{
        AppEntry, AppId, BackendError, FlatpakScope, IconSource, JobPhase, OriginKey,
        PermissionItem,
    },
    tr,
};

use super::{
    ActiveModal, Agora, PushedPage,
    launch::{
        build_search_index, compute_category_apps, compute_category_counts, compute_featured_apps,
        compute_installed_apps, compute_more_app_indices,
    },
};

impl Agora {
    pub(super) fn apply_snapshot(&mut self, mut snapshot: CatalogSnapshot) {
        self.loading = false;
        self.checking_updates = false;
        preserve_cached_app_state(&self.apps, &self.apps_by_id, &mut snapshot.apps);
        self.apps = snapshot.apps;
        self.apps_by_id = self
            .apps
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.id.clone(), index))
            .collect();
        self.rebuild_catalog_views();
        self.search_index = build_search_index(&self.apps);
        self.refresh_matched_apps();
        self.runtimes = snapshot.runtimes;
        self.updates = snapshot.updates;
        self.repos = snapshot.repos;
        self.native_availability = snapshot.native_availability;
        self.flatpak_availability = snapshot.flatpak_availability;
        self.notify_backend_availability_once();
        self.offline_state = snapshot.offline_state;
        self.network_online = snapshot.network_online;
        self.last_checked_epoch = snapshot.last_checked_epoch;
        self.runtimes_rev = self.runtimes_rev.wrapping_add(1);
        self.updates_rev = self.updates_rev.wrapping_add(1);
        self.permissions_rev = self.permissions_rev.wrapping_add(1);
        self.prefetch_explore_icons();
        if let Some(pending_uri) = self.pending_app_uri.take() {
            self.open_app_uri(&pending_uri);
        }
    }

    fn rebuild_catalog_views(&mut self) {
        self.featured_apps = compute_featured_apps(&self.apps);
        self.category_counts = compute_category_counts(&self.apps);
        self.category_apps = compute_category_apps(&self.apps);
        let more_indices = compute_more_app_indices(&self.apps);
        self.more_apps = more_indices
            .into_iter()
            .filter_map(|idx| self.apps.get(idx).cloned())
            .collect::<Vec<_>>()
            .into();
        self.installed_apps = compute_installed_apps(&self.apps);
        self.catalog_rev = self.catalog_rev.wrapping_add(1);
    }

    fn prefetch_explore_icons(&self) {
        if !self.network_online {
            return;
        }
        let featured_ids = self
            .featured_apps
            .iter()
            .filter(|entry| matches!(entry.icon, IconSource::RemoteUrl(_)))
            .map(|entry| entry.id.clone());
        let more_ids = self
            .more_apps
            .iter()
            .filter(|entry| matches!(entry.icon, IconSource::RemoteUrl(_)))
            .map(|entry| entry.id.clone());
        for app_id in featured_ids.chain(more_ids) {
            self.backend.send(BackendCommand::FetchMedia {
                app_id,
                screenshot_index: None,
                full_resolution: false,
            });
        }
    }

    pub(super) fn handle_backend_event(&mut self, event: BackendEvent) {
        match event {
            BackendEvent::CatalogLoaded(snapshot) => self.apply_snapshot(*snapshot),
            BackendEvent::CatalogLoadFailed(error) => {
                self.loading = false;
                self.checking_updates = false;
                self.report_error(&error);
            }
            BackendEvent::UpdatesCheckStarted => {
                self.checking_updates = true;
                self.updates_check_failed = false;
                self.updates_rev = self.updates_rev.wrapping_add(1);
            }
            BackendEvent::UpdatesCheckFailed(error) => {
                self.checking_updates = false;
                self.updates_check_failed = true;
                self.updates_rev = self.updates_rev.wrapping_add(1);
                self.report_error(&error);
            }
            BackendEvent::UpdatesRefreshed {
                updates,
                offline_state,
                last_checked_epoch,
            } => {
                self.checking_updates = false;
                self.updates_check_failed = false;
                self.updates = updates;
                self.offline_state = offline_state;
                self.last_checked_epoch = Some(last_checked_epoch);
                self.updates_rev = self.updates_rev.wrapping_add(1);
            }
            BackendEvent::RuntimesUpdated(runtimes) => {
                self.runtimes = runtimes;
                self.runtimes_rev = self.runtimes_rev.wrapping_add(1);
            }
            BackendEvent::SystemSearchResults {
                generation,
                packages,
            } => {
                if generation == self.search_generation {
                    self.system_search_loading = false;
                    self.system_search_results = packages;
                }
            }
            BackendEvent::RemovalSimulated(Ok(impact)) => {
                self.modal = ActiveModal::ConfirmUninstall {
                    impact,
                    delete_data: false,
                };
            }
            BackendEvent::RemovalSimulated(Err(error))
            | BackendEvent::LocalFileInspected(Err(error))
            | BackendEvent::NoticeError(error) => self.report_error(&error),
            BackendEvent::JobUpdated(job) => {
                if self
                    .jobs
                    .get(&job.id)
                    .is_some_and(|existing| existing.phase == JobPhase::Canceling)
                {
                    return;
                }
                self.jobs.insert(job.id, job);
                self.jobs_rev = self.jobs_rev.wrapping_add(1);
            }
            BackendEvent::JobFinished { job_id, outcome } => {
                self.handle_job_finished(job_id, outcome);
            }
            BackendEvent::ReposUpdated(repos) => {
                self.repos = repos;
                if matches!(self.modal, ActiveModal::AddRemote { .. }) {
                    self.modal = ActiveModal::Sources;
                    self.sender.toast(tr!("toast-sources-updated"));
                }
            }
            BackendEvent::LocalFileInspected(Ok(info)) => {
                let scope = FlatpakScope::from(self.prefs.flatpak_scope);
                self.stack.push(PushedPage::LocalFile {
                    info,
                    flatpak_scope: scope,
                });
            }
            BackendEvent::MediaCached {
                app_id,
                screenshot_index,
                full_resolution,
                path,
            } => self.apply_cached_media(&app_id, screenshot_index, full_resolution, path),
            BackendEvent::MediaFailed {
                app_id,
                screenshot_index,
                ..
            } => self.mark_media_failed(&app_id, screenshot_index),
            BackendEvent::PermissionsLoaded {
                app_id,
                origin,
                permissions,
            } => self.apply_loaded_permissions(&app_id, &origin, permissions),
            BackendEvent::OfflineRebootResult(result) => self.handle_offline_reboot(result),
            BackendEvent::NetworkOnlineChanged(online) => self.network_online = online,
        }
    }

    fn handle_job_finished(&mut self, job_id: u64, outcome: Result<String, BackendError>) {
        self.jobs.remove(&job_id);
        self.jobs_rev = self.jobs_rev.wrapping_add(1);
        match outcome {
            Ok(text) => self.sender.toast(text),
            Err(BackendError::Canceled) => self.sender.toast(tr!("toast-operation-canceled")),
            Err(error) => self.report_error(&error),
        }
    }

    fn handle_offline_reboot(&mut self, result: Result<(), BackendError>) {
        self.modal = ActiveModal::None;
        match result {
            Ok(()) => self.sender.toast(tr!("toast-restarting-for-updates")),
            Err(error) => self.report_error(&error),
        }
    }

    fn notify_backend_availability_once(&mut self) {
        let native_missing = !self.native_availability.is_available();
        let flatpak_missing = !self.flatpak_availability.is_available();
        let mut seen_native = self.prefs.seen_native_unavailable;
        let mut seen_flatpak = self.prefs.seen_flatpak_unavailable;

        if !native_missing {
            seen_native = false;
        }
        if !flatpak_missing {
            seen_flatpak = false;
        }

        if native_missing && flatpak_missing {
            if !(seen_native && seen_flatpak) {
                self.sender.toast(tr!("banner-no-backends"));
                seen_native = true;
                seen_flatpak = true;
            }
        } else if native_missing && !seen_native {
            self.sender.toast(tr!("banner-native-unavailable"));
            seen_native = true;
        } else if flatpak_missing && !seen_flatpak {
            self.sender.toast(tr!("banner-flatpak-unavailable"));
            seen_flatpak = true;
        }

        if seen_native != self.prefs.seen_native_unavailable
            || seen_flatpak != self.prefs.seen_flatpak_unavailable
        {
            self.change_prefs(move |prefs| {
                prefs.seen_native_unavailable = seen_native;
                prefs.seen_flatpak_unavailable = seen_flatpak;
            });
        }
    }

    fn apply_cached_media(
        &mut self,
        app_id: &AppId,
        screenshot_index: Option<usize>,
        full_resolution: bool,
        path: PathBuf,
    ) {
        let Some(&app_index) = self.apps_by_id.get(app_id) else {
            return;
        };
        let Some(app_arc) = self.apps.get_mut(app_index) else {
            return;
        };
        let app = Arc::make_mut(app_arc);
        match screenshot_index {
            None => {
                app.icon = IconSource::LocalFile(path);
                self.rebuild_catalog_views();
            }
            Some(index) => {
                if let Some(shot) = app.screenshots.get_mut(index) {
                    shot.load_failed = false;
                    if full_resolution {
                        shot.cached_full = Some(path);
                    } else {
                        shot.cached_thumbnail = Some(path);
                    }
                }
            }
        }
    }

    fn mark_media_failed(&mut self, app_id: &AppId, screenshot_index: Option<usize>) {
        let Some(&app_index) = self.apps_by_id.get(app_id) else {
            return;
        };
        if let Some(index) = screenshot_index
            && let Some(app_arc) = self.apps.get_mut(app_index)
            && app_arc
                .screenshots
                .get(index)
                .is_some_and(|shot| shot.display_path().is_none())
            && let Some(shot) = Arc::make_mut(app_arc).screenshots.get_mut(index)
        {
            shot.load_failed = true;
        }
    }

    fn apply_loaded_permissions(
        &mut self,
        app_id: &AppId,
        origin_key: &OriginKey,
        permissions: Option<Vec<PermissionItem>>,
    ) {
        let Some(&app_index) = self.apps_by_id.get(app_id) else {
            return;
        };
        if let Some(perms) = permissions
            && let Some(app_arc) = self.apps.get_mut(app_index)
            && let Some(origin) = Arc::make_mut(app_arc)
                .origins
                .iter_mut()
                .find(|item| item.key == *origin_key)
        {
            origin.permissions = Some(perms);
            self.permissions_rev = self.permissions_rev.wrapping_add(1);
        }
    }

    pub(super) fn report_error(&mut self, error: &BackendError) {
        if matches!(error, BackendError::AuthorizationDenied) {
            self.sender.toast(tr!("toast-auth-canceled"));
            return;
        }
        let message = error.to_string();
        if let ActiveModal::AddRemote { error: err, .. } = &mut self.modal {
            *err = Some(message);
            return;
        }
        self.error_banner = Some(message);
    }
}

fn preserve_cached_app_state(
    old_apps: &[Arc<AppEntry>],
    old_by_id: &HashMap<AppId, usize>,
    next_apps: &mut [Arc<AppEntry>],
) {
    if old_apps.is_empty() {
        return;
    }
    for next_arc in next_apps.iter_mut() {
        let Some(&old_idx) = old_by_id.get(&next_arc.id) else {
            continue;
        };
        let Some(old) = old_apps.get(old_idx) else {
            continue;
        };
        if !entry_needs_cached_carryover(old, next_arc) {
            continue;
        }
        carry_over_entry_cache(old, Arc::make_mut(next_arc));
    }
}

fn entry_needs_cached_carryover(old: &AppEntry, next: &AppEntry) -> bool {
    let icon_needed = matches!(next.icon, IconSource::RemoteUrl(_))
        && matches!(old.icon, IconSource::LocalFile(_));
    let shots_needed = next.screenshots.iter().any(|shot| {
        (shot.cached_thumbnail.is_none() || shot.cached_full.is_none())
            && old.screenshots.iter().any(|prev| {
                prev.full_url == shot.full_url
                    && (prev.cached_thumbnail.is_some() || prev.cached_full.is_some())
            })
    });
    let perms_needed = next.origins.iter().any(|origin| {
        origin.permissions.is_none()
            && old
                .origin(&origin.key)
                .is_some_and(|prev| prev.permissions.is_some())
    });
    icon_needed || shots_needed || perms_needed
}

fn carry_over_entry_cache(old: &AppEntry, next: &mut AppEntry) {
    if matches!(next.icon, IconSource::RemoteUrl(_)) && matches!(old.icon, IconSource::LocalFile(_))
    {
        next.icon = old.icon.clone();
    }
    for shot in &mut next.screenshots {
        let Some(prev) = old
            .screenshots
            .iter()
            .find(|item| item.full_url == shot.full_url)
        else {
            continue;
        };
        if shot.cached_thumbnail.is_none() && prev.cached_thumbnail.is_some() {
            shot.cached_thumbnail.clone_from(&prev.cached_thumbnail);
            shot.load_failed = false;
        }
        if shot.cached_full.is_none() && prev.cached_full.is_some() {
            shot.cached_full.clone_from(&prev.cached_full);
            shot.load_failed = false;
        }
    }
    for origin in &mut next.origins {
        if origin.permissions.is_none()
            && let Some(prev) = old.origin(&origin.key)
            && prev.permissions.is_some()
        {
            origin.permissions.clone_from(&prev.permissions);
        }
    }
}
