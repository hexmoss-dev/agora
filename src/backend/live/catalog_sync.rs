use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    os::fd::AsFd,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use futures_util::future::{Either, join, join3, select};
use meridian_desktop::apps::Watcher;

use crate::{
    backend::{BackendEvent, CatalogSnapshot, flatpak, packagekit::PackageKitClient, power},
    catalog::{
        self, appstream,
        cache::{
            DiskCatalogCache, compute_appstream_fingerprint, default_cache_path, load_disk_cache,
            save_disk_cache,
        },
        media::MediaCache,
    },
    i18n::active_locale,
    model::{
        AppEntry, BackendAvailability, BackendError, FlatpakScope, IconSource, OfflineUpdateState,
        OriginKey, PendingUpdate, RepoKind, RepoSource, RuntimeEntry,
    },
};

use super::LiveCoordinator;

const EXTERNAL_WATCH_DEBOUNCE: Duration = Duration::from_millis(600);

pub(super) fn start_desktop_watcher(coordinator: &Rc<RefCell<LiveCoordinator>>) {
    let Ok(watcher) = Watcher::new() else {
        return;
    };
    let Ok(fd) = watcher.as_fd().try_clone_to_owned() else {
        return;
    };
    let watcher = RefCell::new(watcher);
    let weak = Rc::downgrade(coordinator);
    let debounce: Rc<RefCell<Option<meridian_loop::Source>>> = Rc::default();
    if let Ok(source) = meridian_loop::readable(fd, move || {
        let Some(coord) = weak.upgrade() else {
            return false;
        };
        if !watcher.borrow_mut().changed() {
            return true;
        }
        let coord_for_reload = Rc::clone(&coord);
        let timer = meridian_loop::after(EXTERNAL_WATCH_DEBOUNCE, move || {
            let busy = {
                let state = coord_for_reload.borrow();
                state.is_busy()
            };
            if !busy {
                meridian_loop::spawn(sync_catalog(coord_for_reload, false));
            }
        });
        debounce.replace(Some(timer));
        true
    }) {
        coordinator.borrow_mut().desktop_watch = Some(source);
    }
}

pub(super) fn start_network_watcher(coordinator: &Rc<RefCell<LiveCoordinator>>) {
    let weak = Rc::downgrade(coordinator);
    meridian_loop::spawn(async move {
        power::watch_network_online(move |online| {
            if let Some(coord) = weak.upgrade() {
                let mut state = coord.borrow_mut();
                state.network_online = online;
                state.emit(BackendEvent::NetworkOnlineChanged(online));
            }
        })
        .await;
    });
}

struct NativeLocalState {
    installed: HashMap<String, catalog::NativePackageState>,
    repos: Vec<RepoSource>,
    offline_state: OfflineUpdateState,
}

async fn query_native_local_state(
    pk: Option<&PackageKitClient>,
    fallback_installed: &HashMap<String, catalog::NativePackageState>,
) -> NativeLocalState {
    let Some(client) = pk else {
        return NativeLocalState {
            installed: HashMap::new(),
            repos: Vec::new(),
            offline_state: OfflineUpdateState::None,
        };
    };
    let installed = match client.installed_packages().await {
        Ok(installed) => installed,
        Err(error) => {
            tracing::warn!("PackageKit installed package query failed: {error}");
            fallback_installed.clone()
        }
    };
    let repos = match client.list_repos().await {
        Ok(repos) => repos,
        Err(error) => {
            tracing::warn!("PackageKit repository list query failed: {error}");
            Vec::new()
        }
    };
    let offline_state = client.offline_state().await;
    NativeLocalState {
        installed,
        repos,
        offline_state,
    }
}

pub(super) async fn load_initial(this: Rc<RefCell<LiveCoordinator>>) {
    let locale = current_locale();
    let cache_path = default_cache_path();
    let media = this.borrow().media.clone();

    let cached = meridian_loop::off_thread(move || {
        let mut disk = load_disk_cache(&cache_path)?;
        if disk.locale != locale {
            return None;
        }
        hydrate_cached_icons(&mut disk.apps, &media);
        Some(disk)
    })
    .await
    .ok()
    .flatten();

    if let Some(disk) = cached {
        let mut state = this.borrow_mut();
        if state.load_generation == 0 {
            let native_avail = availability_from_bool(disk.native_available);
            let flatpak_avail = availability_from_bool(disk.flatpak_available);
            state.cached_fingerprint = Some(disk.appstream_fingerprint);
            state.cached_native_ok = disk.native_available;
            state.cached_flatpak_ok = disk.flatpak_available;
            state.apps.clone_from(&disk.apps);
            state.runtimes.clone_from(&disk.runtimes);
            state.native_availability = native_avail.clone();
            state.flatpak_availability = flatpak_avail.clone();
            state.emit(BackendEvent::CatalogLoaded(Box::new(CatalogSnapshot {
                apps: disk.apps,
                runtimes: disk.runtimes,
                updates: Vec::new(),
                repos: disk.repos,
                native_availability: native_avail,
                flatpak_availability: flatpak_avail,
                offline_state: OfflineUpdateState::None,
                network_online: true,
                last_checked_epoch: disk.last_checked_epoch,
            })));
        }
    }

    sync_catalog(this, false).await;
}

pub(super) async fn sync_catalog(this: Rc<RefCell<LiveCoordinator>>, force_reload: bool) {
    let generation = {
        let mut state = this.borrow_mut();
        state.load_generation = state.load_generation.wrapping_add(1);
        state.load_generation
    };

    let (existing_pk, cold_start) = {
        let state = this.borrow();
        (state.pk.clone(), state.apps.is_empty())
    };
    let pk_future = async {
        if let Some(client) = existing_pk {
            Ok(client)
        } else {
            PackageKitClient::connect().await
        }
    };

    if cold_start && !force_reload {
        sync_cold_catalog(this, generation, pk_future).await;
        return;
    }

    let local_fp_future = meridian_loop::off_thread(|| {
        let fingerprint = compute_appstream_fingerprint();
        let fp = flatpak::load_local_snapshot(false);
        (fingerprint, fp)
    });

    let (network, pk_probe, fp_res) =
        join3(power::query_network_status(), pk_future, local_fp_future).await;

    let (pk, native_availability) = unpack_pk_probe(pk_probe);
    let Ok((fingerprint, fp)) = fp_res else {
        this.borrow()
            .emit(BackendEvent::CatalogLoadFailed(BackendError::Failed(
                "Catalog worker failed".to_owned(),
            )));
        return;
    };

    let native_ok = native_availability.is_available();
    let flatpak_ok = fp.availability.is_available();
    let (can_reuse, base_apps, media, prev_native_installed) = {
        let state = this.borrow();
        let matches_cache = !force_reload
            && !state.apps.is_empty()
            && state.cached_fingerprint == Some(fingerprint)
            && state.cached_native_ok == native_ok
            && state.cached_flatpak_ok == flatpak_ok;
        (
            matches_cache,
            matches_cache.then(|| state.apps.clone()),
            state.media.clone(),
            state.native_installed.clone(),
        )
    };

    let fp_remotes = configured_flatpak_remotes(&fp.repos);
    let (apps, native) = match resolve_apps_and_native(
        ResolveAppsInput {
            base_apps,
            fp_installed: fp.installed,
            fp_remotes,
            media,
            native_ok,
            flatpak_ok,
        },
        pk.as_ref(),
        &prev_native_installed,
    )
    .await
    {
        Ok(resolved) => resolved,
        Err(error) => {
            this.borrow().emit(BackendEvent::CatalogLoadFailed(error));
            return;
        }
    };

    let mut repos = fp.repos;
    repos.extend(native.repos);
    finish_sync(
        this,
        generation,
        force_reload,
        CatalogCommit {
            pk,
            native_availability,
            flatpak_availability: fp.availability,
            fingerprint,
            apps,
            runtimes: fp.runtimes,
            repos,
            native_installed: native.installed,
            offline_state: native.offline_state,
            network_online: network.online,
            can_reuse,
        },
    );
}

async fn sync_cold_catalog(
    this: Rc<RefCell<LiveCoordinator>>,
    generation: u64,
    pk_future: impl std::future::Future<Output = Result<PackageKitClient, BackendAvailability>>,
) {
    let media = this.borrow().media.clone();
    let local_future = meridian_loop::off_thread(|| {
        let fingerprint = compute_appstream_fingerprint();
        let fp = flatpak::load_local_snapshot(false);
        let records = appstream::load_pool_records(true, fp.availability.is_available());
        (fingerprint, fp, records)
    });

    let mut pk_pin = std::pin::pin!(pk_future);
    let mut local_pin = std::pin::pin!(local_future);
    let network = power::query_network_status().await;

    let (pk_ready, local_res) = match select(pk_pin.as_mut(), local_pin.as_mut()).await {
        Either::Left((pk_probe, remaining_local)) => (Some(pk_probe), remaining_local.await),
        Either::Right((local_res, _)) => (None, local_res),
    };

    let Ok((fingerprint, fp, records)) = local_res else {
        this.borrow()
            .emit(BackendEvent::CatalogLoadFailed(BackendError::Failed(
                "Catalog worker failed".to_owned(),
            )));
        return;
    };

    let flatpak_ok = fp.availability.is_available();
    let fp_remotes = configured_flatpak_remotes(&fp.repos);

    let preview_ctx = ColdPreviewContext {
        this: &this,
        generation,
        fp: &fp,
        fp_remotes: &fp_remotes,
        media: &media,
        network_online: network.online,
    };
    let Some((pk_probe, source)) = preview_ctx
        .resolve_pk_and_source(pk_ready, pk_pin, records)
        .await
    else {
        this.borrow()
            .emit(BackendEvent::CatalogLoadFailed(BackendError::Failed(
                "Catalog merge worker failed".to_owned(),
            )));
        return;
    };

    let (pk, native_availability) = unpack_pk_probe(pk_probe);
    let native_ok = native_availability.is_available();
    let prev_native_installed = this.borrow().native_installed.clone();
    let native = query_native_local_state(pk.as_ref(), &prev_native_installed).await;
    let installed_native = native.installed.clone();
    let Ok(apps) = meridian_loop::off_thread(move || {
        let mut apps = source.finalize(
            &fp.installed,
            &fp_remotes,
            &installed_native,
            native_ok,
            flatpak_ok,
        );
        hydrate_cached_icons(&mut apps, &media);
        apps
    })
    .await
    else {
        this.borrow()
            .emit(BackendEvent::CatalogLoadFailed(BackendError::Failed(
                "Catalog merge worker failed".to_owned(),
            )));
        return;
    };

    let mut repos = fp.repos;
    repos.extend(native.repos);
    finish_sync(
        this,
        generation,
        false,
        CatalogCommit {
            pk,
            native_availability,
            flatpak_availability: fp.availability,
            fingerprint,
            apps,
            runtimes: fp.runtimes,
            repos,
            native_installed: native.installed,
            offline_state: native.offline_state,
            network_online: network.online,
            can_reuse: false,
        },
    );
}

enum ColdCatalogSource {
    Unmerged(Vec<catalog::AppStreamRecord>),
    Preview {
        apps: Vec<Arc<AppEntry>>,
        deferred_inferred: Vec<catalog::AppStreamRecord>,
    },
}

impl ColdCatalogSource {
    fn finalize(
        self,
        fp_installed: &[catalog::FlatpakInstalledState],
        fp_remotes: &[(FlatpakScope, String)],
        native_installed: &HashMap<String, catalog::NativePackageState>,
        native_ok: bool,
        flatpak_ok: bool,
    ) -> Vec<Arc<AppEntry>> {
        match self {
            Self::Unmerged(records) => catalog::merge_catalog(
                records,
                fp_installed,
                fp_remotes,
                native_installed,
                native_ok,
                flatpak_ok,
            ),
            Self::Preview {
                apps,
                deferred_inferred,
            } => reconcile_cold_preview(
                apps,
                deferred_inferred,
                fp_installed,
                native_installed,
                native_ok,
                flatpak_ok,
            ),
        }
    }
}

fn split_cold_preview_records(
    records: Vec<catalog::AppStreamRecord>,
) -> (Vec<catalog::AppStreamRecord>, Vec<catalog::AppStreamRecord>) {
    records.into_iter().partition(|record| {
        !(record.flatpak_bundle.is_none()
            && record.native_pkgnames.is_empty()
            && !record.inferred_pkgnames.is_empty())
    })
}

fn reconcile_cold_preview<S: std::hash::BuildHasher>(
    mut apps: Vec<Arc<AppEntry>>,
    deferred_inferred: Vec<catalog::AppStreamRecord>,
    flatpak_installed: &[catalog::FlatpakInstalledState],
    native_installed: &HashMap<String, catalog::NativePackageState, S>,
    native_ok: bool,
    flatpak_ok: bool,
) -> Vec<Arc<AppEntry>> {
    if !native_ok {
        strip_native_origins(&mut apps);
        return apps;
    }
    catalog::reconcile_installed_state(&mut apps, flatpak_installed, native_installed, flatpak_ok);
    if !deferred_inferred.is_empty() && !native_installed.is_empty() {
        let inferred =
            catalog::merge_catalog(deferred_inferred, &[], &[], native_installed, true, false);
        merge_inferred_entries(&mut apps, inferred);
    }
    apps
}

fn strip_native_origins(apps: &mut Vec<Arc<AppEntry>>) {
    apps.retain_mut(|entry_arc| {
        let has_native = entry_arc
            .origins
            .iter()
            .any(|origin| matches!(origin.key, OriginKey::Native { .. }));
        if has_native {
            Arc::make_mut(entry_arc)
                .origins
                .retain(|origin| !matches!(origin.key, OriginKey::Native { .. }));
        }
        !entry_arc.origins.is_empty()
    });
}

fn merge_inferred_entries(apps: &mut Vec<Arc<AppEntry>>, inferred: Vec<Arc<AppEntry>>) {
    if inferred.is_empty() {
        return;
    }
    let mut by_id: HashMap<String, usize> = apps
        .iter()
        .enumerate()
        .map(|(idx, entry)| (entry.id.as_str().to_ascii_lowercase(), idx))
        .collect();
    let mut appended = false;
    for incoming in inferred {
        let key = incoming.id.as_str().to_ascii_lowercase();
        if let Some(&idx) = by_id.get(&key) {
            let existing = Arc::make_mut(&mut apps[idx]);
            for origin in &incoming.origins {
                existing.merge_origin(origin.clone());
            }
        } else {
            by_id.insert(key, apps.len());
            apps.push(incoming);
            appended = true;
        }
    }
    if appended {
        apps.sort_by_key(|entry| entry.name.to_lowercase());
    }
}

struct ColdPreviewContext<'a> {
    this: &'a Rc<RefCell<LiveCoordinator>>,
    generation: u64,
    fp: &'a flatpak::LocalFlatpakSnapshot,
    fp_remotes: &'a [(FlatpakScope, String)],
    media: &'a MediaCache,
    network_online: bool,
}

impl ColdPreviewContext<'_> {
    async fn resolve_pk_and_source(
        &self,
        pk_ready: Option<Result<PackageKitClient, BackendAvailability>>,
        pk_pin: std::pin::Pin<
            &mut impl std::future::Future<Output = Result<PackageKitClient, BackendAvailability>>,
        >,
        records: Vec<catalog::AppStreamRecord>,
    ) -> Option<(
        Result<PackageKitClient, BackendAvailability>,
        ColdCatalogSource,
    )> {
        if let Some(ready) = pk_ready {
            return Some((ready, ColdCatalogSource::Unmerged(records)));
        }
        // Show the catalog immediately while a cold packagekitd daemon finishes activating.
        let (preview_apps, deferred_inferred) = self.emit_preview(records).await?;
        Some((
            pk_pin.await,
            ColdCatalogSource::Preview {
                apps: preview_apps,
                deferred_inferred,
            },
        ))
    }

    async fn emit_preview(
        &self,
        records: Vec<catalog::AppStreamRecord>,
    ) -> Option<(Vec<Arc<AppEntry>>, Vec<catalog::AppStreamRecord>)> {
        let (preview_records, deferred_inferred) = split_cold_preview_records(records);
        let preview_fp = self.fp.installed.clone();
        let preview_remotes = self.fp_remotes.to_vec();
        let preview_media = self.media.clone();
        let flatpak_ok = self.fp.availability.is_available();
        let preview_apps = meridian_loop::off_thread(move || {
            let mut apps = catalog::merge_catalog(
                preview_records,
                &preview_fp,
                &preview_remotes,
                &HashMap::new(),
                true,
                flatpak_ok,
            );
            hydrate_cached_icons(&mut apps, &preview_media);
            apps
        })
        .await
        .ok()?;
        let state = self.this.borrow();
        if state.load_generation == self.generation {
            state.emit(BackendEvent::CatalogLoaded(Box::new(CatalogSnapshot {
                apps: preview_apps.clone(),
                runtimes: self.fp.runtimes.clone(),
                updates: Vec::new(),
                repos: self.fp.repos.clone(),
                native_availability: BackendAvailability::Available,
                flatpak_availability: self.fp.availability.clone(),
                offline_state: OfflineUpdateState::None,
                network_online: self.network_online,
                last_checked_epoch: state.last_checked_epoch,
            })));
        }
        Some((preview_apps, deferred_inferred))
    }
}

fn finish_sync(
    this: Rc<RefCell<LiveCoordinator>>,
    generation: u64,
    force_reload: bool,
    commit: CatalogCommit,
) {
    match commit_catalog_snapshot(&this, generation, commit) {
        CommitOutcome::Stale => return,
        CommitOutcome::Committed => {}
        CommitOutcome::SaveCache(disk) => persist_disk_cache_async(disk),
    }

    // Defer remote update and unused-runtime queries until after CatalogLoaded so Explore is interactive.
    meridian_loop::spawn(load_updates_background(this, force_reload, generation));
}

fn unpack_pk_probe(
    probe: Result<PackageKitClient, BackendAvailability>,
) -> (Option<PackageKitClient>, BackendAvailability) {
    match probe {
        Ok(client) => (Some(client), BackendAvailability::Available),
        Err(unavailable) => (None, unavailable),
    }
}

fn configured_flatpak_remotes(repos: &[RepoSource]) -> Vec<(FlatpakScope, String)> {
    repos
        .iter()
        .filter(|repo| repo.enabled)
        .filter_map(|repo| match repo.kind {
            RepoKind::Flatpak(scope) => Some((scope, repo.id.clone())),
            RepoKind::Native => None,
        })
        .collect()
}

enum CommitOutcome {
    Stale,
    Committed,
    SaveCache(DiskCatalogCache),
}

struct CatalogCommit {
    pk: Option<PackageKitClient>,
    native_availability: BackendAvailability,
    flatpak_availability: BackendAvailability,
    fingerprint: u64,
    apps: Vec<Arc<AppEntry>>,
    runtimes: Vec<RuntimeEntry>,
    repos: Vec<RepoSource>,
    native_installed: HashMap<String, catalog::NativePackageState>,
    offline_state: OfflineUpdateState,
    network_online: bool,
    can_reuse: bool,
}

fn commit_catalog_snapshot(
    this: &Rc<RefCell<LiveCoordinator>>,
    generation: u64,
    commit: CatalogCommit,
) -> CommitOutcome {
    let mut state = this.borrow_mut();
    if state.load_generation != generation {
        return CommitOutcome::Stale;
    }
    let native_ok = commit.native_availability.is_available();
    let flatpak_ok = commit.flatpak_availability.is_available();
    let should_save = !commit.can_reuse || state.disk_cache_dirty;
    let last_checked_epoch = state.last_checked_epoch;

    state.pk = commit.pk;
    state.native_availability = commit.native_availability.clone();
    state.flatpak_availability = commit.flatpak_availability.clone();
    state.cached_fingerprint = Some(commit.fingerprint);
    state.cached_native_ok = native_ok;
    state.cached_flatpak_ok = flatpak_ok;
    state.disk_cache_dirty = false;
    state.apps.clone_from(&commit.apps);
    state.runtimes.clone_from(&commit.runtimes);
    state.native_installed = commit.native_installed;
    state.network_online = commit.network_online;
    state.emit(BackendEvent::CatalogLoaded(Box::new(CatalogSnapshot {
        apps: commit.apps.clone(),
        runtimes: commit.runtimes.clone(),
        updates: state.updates.clone(),
        repos: commit.repos.clone(),
        native_availability: commit.native_availability,
        flatpak_availability: commit.flatpak_availability,
        offline_state: commit.offline_state,
        network_online: commit.network_online,
        last_checked_epoch,
    })));

    if should_save {
        CommitOutcome::SaveCache(DiskCatalogCache {
            locale: current_locale(),
            appstream_fingerprint: commit.fingerprint,
            native_available: native_ok,
            flatpak_available: flatpak_ok,
            apps: commit.apps,
            runtimes: commit.runtimes,
            repos: commit.repos,
            last_checked_epoch,
        })
    } else {
        CommitOutcome::Committed
    }
}

struct ResolveAppsInput {
    base_apps: Option<Vec<Arc<AppEntry>>>,
    fp_installed: Vec<catalog::FlatpakInstalledState>,
    fp_remotes: Vec<(FlatpakScope, String)>,
    media: MediaCache,
    native_ok: bool,
    flatpak_ok: bool,
}

async fn resolve_apps_and_native(
    input: ResolveAppsInput,
    pk: Option<&PackageKitClient>,
    prev_native_installed: &HashMap<String, catalog::NativePackageState>,
) -> Result<(Vec<Arc<AppEntry>>, NativeLocalState), BackendError> {
    let ResolveAppsInput {
        base_apps,
        fp_installed,
        fp_remotes,
        media,
        native_ok,
        flatpak_ok,
    } = input;
    if let Some(mut cached_apps) = base_apps {
        let native = query_native_local_state(pk, prev_native_installed).await;
        let installed_native = native.installed.clone();
        let reconciled = meridian_loop::off_thread(move || {
            catalog::reconcile_installed_state(
                &mut cached_apps,
                &fp_installed,
                &installed_native,
                flatpak_ok,
            );
            hydrate_cached_icons(&mut cached_apps, &media);
            cached_apps
        })
        .await
        .map_err(|_| BackendError::Failed("Catalog reconcile worker failed".to_owned()))?;
        return Ok((reconciled, native));
    }

    let records_future =
        meridian_loop::off_thread(move || appstream::load_pool_records(native_ok, flatpak_ok));
    let native = query_native_local_state(pk, prev_native_installed).await;
    let records = records_future
        .await
        .map_err(|_| BackendError::Failed("AppStream worker failed".to_owned()))?;
    let installed_native = native.installed.clone();
    let merged = meridian_loop::off_thread(move || {
        let mut apps = catalog::merge_catalog(
            records,
            &fp_installed,
            &fp_remotes,
            &installed_native,
            native_ok,
            flatpak_ok,
        );
        hydrate_cached_icons(&mut apps, &media);
        apps
    })
    .await
    .map_err(|_| BackendError::Failed("Catalog merge worker failed".to_owned()))?;
    Ok((merged, native))
}

fn persist_disk_cache_async(disk: DiskCatalogCache) {
    let path = default_cache_path();
    meridian_loop::spawn(async move {
        let res = meridian_loop::off_thread(move || save_disk_cache(&path, &disk)).await;
        if let Ok(Err(error)) = res {
            tracing::debug!("could not save catalog disk cache: {error}");
        }
    });
}

async fn load_updates_background(
    this: Rc<RefCell<LiveCoordinator>>,
    refresh_remote: bool,
    generation: u64,
) {
    let (pk, flatpak_ok) = {
        let state = this.borrow();
        if state.load_generation != generation {
            return;
        }
        state.emit(BackendEvent::UpdatesCheckStarted);
        (state.pk.clone(), state.flatpak_availability.is_available())
    };

    let fp_future = meridian_loop::off_thread(move || {
        if flatpak_ok {
            let (updates, error) = flatpak::list_updates(refresh_remote);
            let unused = flatpak::list_unused_ref_keys();
            (updates, error, unused)
        } else {
            (Vec::new(), None, HashSet::new())
        }
    });
    let native_future = async {
        let Some(client) = pk.as_ref() else {
            return (Vec::new(), None, OfflineUpdateState::None);
        };
        let (updates, error) = match client.list_updates(true).await {
            Ok(updates) => (updates, None),
            Err(error) => {
                tracing::warn!("PackageKit update check failed: {error}");
                (Vec::new(), Some(error))
            }
        };
        let offline = client.offline_state().await;
        (updates, error, offline)
    };

    let (fp_res, (native_updates, native_error, offline_state)) =
        join(fp_future, native_future).await;
    let (fp_updates, fp_error, unused_keys) = match fp_res {
        Ok(res) => res,
        Err(_) => (
            Vec::new(),
            Some(BackendError::Failed(
                "Flatpak update worker panicked".to_owned(),
            )),
            HashSet::new(),
        ),
    };
    let update_error = native_error.or(fp_error);

    let (apps, native_installed) = {
        let state = this.borrow();
        if state.load_generation != generation {
            return;
        }
        (state.apps.clone(), state.native_installed.clone())
    };

    let enriched = meridian_loop::off_thread(move || {
        let mut updates = enrich_flatpak_updates(fp_updates, &apps);
        updates.extend(enrich_native_updates(
            native_updates,
            &apps,
            &native_installed,
        ));
        updates
    })
    .await
    .unwrap_or_default();

    let now_epoch = jiff::Timestamp::now().as_second();
    let mut state = this.borrow_mut();
    if state.load_generation != generation {
        return;
    }
    let mut runtimes_changed = false;
    for runtime in &mut state.runtimes {
        let is_unused =
            unused_keys.contains(&(runtime.scope, format!("{}/{}", runtime.id, runtime.branch)));
        if runtime.unused != is_unused {
            runtime.unused = is_unused;
            runtimes_changed = true;
        }
    }
    if runtimes_changed {
        state.emit(BackendEvent::RuntimesUpdated(state.runtimes.clone()));
    }
    if let Some(error) = update_error {
        if enriched.is_empty() {
            state.emit(BackendEvent::UpdatesCheckFailed(error));
            return;
        }
        state.emit(BackendEvent::NoticeError(error));
    }
    state.updates.clone_from(&enriched);
    state.last_checked_epoch = Some(now_epoch);
    state.emit(BackendEvent::UpdatesRefreshed {
        updates: enriched,
        offline_state,
        last_checked_epoch: now_epoch,
    });
}

fn availability_from_bool(ok: bool) -> BackendAvailability {
    if ok {
        BackendAvailability::Available
    } else {
        BackendAvailability::Unavailable(String::new())
    }
}

fn current_locale() -> String {
    active_locale().unwrap_or_else(|| "C".to_owned())
}

fn hydrate_cached_icons(apps: &mut [Arc<AppEntry>], media: &MediaCache) {
    let index = media.index_cached_files();
    if index.is_empty() {
        return;
    }
    for app_arc in apps {
        if let IconSource::RemoteUrl(url) = &app_arc.icon
            && let Some(path) = MediaCache::lookup_indexed(&index, url)
        {
            Arc::make_mut(app_arc).icon = IconSource::LocalFile(path);
        }
    }
}

fn enrich_flatpak_updates(
    updates: Vec<PendingUpdate>,
    apps: &[Arc<AppEntry>],
) -> Vec<PendingUpdate> {
    let by_origin: HashMap<&OriginKey, (&AppEntry, &crate::model::OriginInfo)> = apps
        .iter()
        .flat_map(|app| {
            app.origins
                .iter()
                .map(move |origin| (&origin.key, (app.as_ref(), origin)))
        })
        .collect();

    updates
        .into_iter()
        .map(|mut update| {
            if let Some(&(app, origin)) = by_origin.get(&update.origin) {
                update.name.clone_from(&app.name);
                update.icon = app.icon.clone();
                if let Some(version) = origin.available_version.as_deref()
                    && !version.is_empty()
                    && update.old_version.as_deref() != Some(version)
                {
                    update.new_version = version.to_owned();
                }
            }
            update
        })
        .collect()
}

fn enrich_native_updates(
    updates: Vec<PendingUpdate>,
    apps: &[Arc<AppEntry>],
    native_installed: &HashMap<String, catalog::NativePackageState>,
) -> Vec<PendingUpdate> {
    let mut pkg_to_app: HashMap<&str, &AppEntry> = HashMap::new();
    for app in apps {
        for origin in &app.origins {
            if let OriginKey::Native { package_name, .. } = &origin.key {
                pkg_to_app.insert(package_name.as_str(), app.as_ref());
            }
        }
    }

    updates
        .into_iter()
        .map(|mut update| {
            if let OriginKey::Native { package_name, .. } = &update.origin {
                if let Some(installed) = native_installed.get(package_name) {
                    update.old_version = Some(installed.version.clone());
                }
                if let Some(app) = pkg_to_app.get(package_name.as_str()) {
                    update.app_id = Some(app.id.clone());
                    update.name.clone_from(&app.name);
                    update.icon = app.icon.clone();
                }
            }
            update
        })
        .collect()
}

#[cfg(test)]
mod tests;
