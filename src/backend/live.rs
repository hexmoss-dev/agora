mod catalog_sync;
mod cold_catalog;
mod jobs;
mod media_queue;

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    rc::Rc,
    sync::{Arc, atomic::AtomicBool},
};

use crate::{
    backend::{
        BackendCommand, BackendEvent, BackendHandle,
        flatpak::{self, TransactionSpec},
        flatpak_worker::FlatpakWorkerHandle,
        local::inspect_local_file,
        packagekit::PackageKitClient,
        power,
    },
    catalog::{NativePackageState, media::MediaCache},
    model::{
        AppEntry, AppId, BackendAvailability, BackendError, FlatpakScope, OriginKey, PendingUpdate,
        RemovalImpact, RepoKind, RuntimeEntry,
    },
};

use self::jobs::NativeQueuedJob;

pub fn spawn_live_backend() -> BackendHandle {
    let (cmd_tx, cmd_rx) = async_channel::unbounded();
    let (evt_tx, evt_rx) = async_channel::unbounded();
    let coordinator = Rc::new(RefCell::new(LiveCoordinator::new(evt_tx)));
    catalog_sync::start_desktop_watcher(&coordinator);
    catalog_sync::start_network_watcher(&coordinator);

    meridian_loop::spawn(async move {
        while let Ok(command) = cmd_rx.recv().await {
            LiveCoordinator::dispatch(Rc::clone(&coordinator), command);
        }
    });

    BackendHandle::new(cmd_tx, evt_rx)
}

struct LiveCoordinator {
    tx: async_channel::Sender<BackendEvent>,
    pk: Option<PackageKitClient>,
    native_availability: BackendAvailability,
    flatpak_availability: BackendAvailability,
    apps: Vec<Arc<AppEntry>>,
    apps_by_id: HashMap<AppId, usize>,
    runtimes: Vec<RuntimeEntry>,
    updates: Vec<PendingUpdate>,
    native_installed: HashMap<String, NativePackageState>,
    media: MediaCache,
    load_generation: u64,
    cached_fingerprint: Option<u64>,
    cached_native_ok: bool,
    cached_flatpak_ok: bool,
    disk_cache_dirty: bool,
    last_checked_epoch: Option<i64>,
    next_job_id: u64,
    flatpak_workers: HashMap<u64, Arc<FlatpakWorkerHandle>>,
    user_fp_queue: VecDeque<TransactionSpec>,
    system_fp_queue: VecDeque<TransactionSpec>,
    user_fp_running: bool,
    system_fp_running: bool,
    pk_tx_paths: HashMap<u64, String>,
    native_cancels: HashMap<u64, Arc<AtomicBool>>,
    active_native_job: Option<u64>,
    pending_pk_cancels: HashSet<u64>,
    latest_search_gen: u64,
    active_search_tx: Option<(u64, String)>,
    native_queue: VecDeque<NativeQueuedJob>,
    native_running: bool,
    media_in_flight: HashSet<(AppId, Option<usize>, bool)>,
    media_queue: VecDeque<(AppId, Option<usize>, bool)>,
    media_active_count: usize,
    permissions_in_flight: HashSet<OriginKey>,
    permissions_queue: VecDeque<(AppId, OriginKey, bool)>,
    permissions_active_count: usize,
    network_online: bool,
    desktop_watch: Option<meridian_loop::Source>,
}

impl LiveCoordinator {
    fn new(tx: async_channel::Sender<BackendEvent>) -> Self {
        Self {
            tx,
            pk: None,
            native_availability: BackendAvailability::Available,
            flatpak_availability: BackendAvailability::Available,
            apps: Vec::new(),
            apps_by_id: HashMap::new(),
            runtimes: Vec::new(),
            updates: Vec::new(),
            native_installed: HashMap::new(),
            media: MediaCache::default_location(),
            load_generation: 0,
            cached_fingerprint: None,
            cached_native_ok: false,
            cached_flatpak_ok: false,
            disk_cache_dirty: false,
            last_checked_epoch: None,
            next_job_id: 1,
            flatpak_workers: HashMap::new(),
            user_fp_queue: VecDeque::new(),
            system_fp_queue: VecDeque::new(),
            user_fp_running: false,
            system_fp_running: false,
            pk_tx_paths: HashMap::new(),
            native_cancels: HashMap::new(),
            active_native_job: None,
            pending_pk_cancels: HashSet::new(),
            latest_search_gen: 0,
            active_search_tx: None,
            native_queue: VecDeque::new(),
            native_running: false,
            media_in_flight: HashSet::new(),
            media_queue: VecDeque::new(),
            media_active_count: 0,
            permissions_in_flight: HashSet::new(),
            permissions_queue: VecDeque::new(),
            permissions_active_count: 0,
            network_online: true,
            desktop_watch: None,
        }
    }

    const fn alloc_job_id(&mut self) -> u64 {
        let id = self.next_job_id;
        self.next_job_id += 1;
        id
    }

    fn set_apps(&mut self, apps: &[Arc<AppEntry>]) {
        self.apps.clear();
        self.apps.extend_from_slice(apps);
        self.apps_by_id = self
            .apps
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.id.clone(), index))
            .collect();
    }

    fn is_busy(&self) -> bool {
        self.native_running
            || self.user_fp_running
            || self.system_fp_running
            || !self.flatpak_workers.is_empty()
    }

    const fn flatpak_queue_mut(
        &mut self,
        scope: FlatpakScope,
    ) -> (&mut VecDeque<TransactionSpec>, &mut bool) {
        match scope {
            FlatpakScope::User => (&mut self.user_fp_queue, &mut self.user_fp_running),
            FlatpakScope::System => (&mut self.system_fp_queue, &mut self.system_fp_running),
        }
    }

    fn emit(&self, event: BackendEvent) {
        let _ = self.tx.try_send(event);
    }

    fn dispatch(this: Rc<RefCell<Self>>, command: BackendCommand) {
        match command {
            BackendCommand::LoadInitial => {
                meridian_loop::spawn(catalog_sync::load_initial(this));
            }
            BackendCommand::RefreshUpdates { force } => {
                meridian_loop::spawn(Self::refresh_updates(this, force));
            }
            BackendCommand::SearchSystemPackages { query, generation } => {
                meridian_loop::spawn(Self::search_system_packages(this, query, generation));
            }
            BackendCommand::InstallOrigin {
                app_name, origin, ..
            } => jobs::start_install(this, app_name, origin),
            BackendCommand::SimulateRemove {
                app_id,
                app_name,
                origin,
            } => {
                meridian_loop::spawn(Self::simulate_remove(this, app_id, app_name, origin));
            }
            BackendCommand::RemoveOrigin {
                app_id,
                app_name,
                origin,
                delete_data,
            } => jobs::start_remove(this, app_id, app_name, origin, delete_data),
            BackendCommand::UpdateItem {
                update_id,
                native_offline,
            } => jobs::start_single_update(this, &update_id, native_offline),
            BackendCommand::UpdateAll { native_offline } => {
                jobs::start_update_all(this, native_offline, false);
            }
            BackendCommand::UpdateSystemGroup { native_offline } => {
                jobs::start_update_all(this, native_offline, true);
            }
            BackendCommand::TriggerOfflineReboot => {
                meridian_loop::spawn(Self::trigger_offline_reboot(this));
            }
            BackendCommand::DismissOfflineResult => Self::dismiss_offline_result(&this),
            BackendCommand::CancelJob { job_id } => jobs::cancel_job(&this, job_id),
            BackendCommand::RemoveUnusedRuntimes => jobs::start_remove_unused(&this),
            BackendCommand::ToggleRepo { id, kind, enabled } => {
                meridian_loop::spawn(Self::toggle_repo(this, id, kind, enabled));
            }
            BackendCommand::AddFlatpakRemote { name, url, scope } => {
                meridian_loop::spawn(Self::add_flatpak_remote(this, name, url, scope));
            }
            BackendCommand::RemoveFlatpakRemote { name, scope } => {
                meridian_loop::spawn(Self::remove_flatpak_remote(this, name, scope));
            }
            BackendCommand::InspectLocalFile { path } => Self::inspect_local(this, path),
            BackendCommand::InstallLocalFile {
                info,
                flatpak_scope,
            } => jobs::start_install_local(this, info, flatpak_scope),
            BackendCommand::FetchMedia {
                app_id,
                screenshot_index,
                full_resolution,
            } => media_queue::start_fetch_media(&this, app_id, screenshot_index, full_resolution),
            BackendCommand::FetchPermissions {
                app_id,
                origin,
                installed,
            } => {
                media_queue::start_fetch_permissions(&this, app_id, origin, installed);
            }
            BackendCommand::SyncUpdateTimer { prefs } => {
                meridian_loop::spawn(async move {
                    power::sync_update_timer(&prefs).await;
                });
            }
            BackendCommand::ReconcileUpdateTimer { prefs } => {
                meridian_loop::spawn(async move {
                    power::reconcile_update_timer(&prefs).await;
                });
            }
        }
    }

    fn dismiss_offline_result(this: &Rc<RefCell<Self>>) {
        let pk = this.borrow().pk.clone();
        if let Some(pk) = pk {
            meridian_loop::spawn(async move {
                pk.clear_offline_results().await;
            });
        }
    }

    fn inspect_local(this: Rc<RefCell<Self>>, path: PathBuf) {
        meridian_loop::spawn(async move {
            let result = meridian_loop::off_thread(move || inspect_local_file(&path))
                .await
                .unwrap_or_else(|_| {
                    Err(BackendError::Failed("Inspection worker failed".to_owned()))
                });
            this.borrow().emit(BackendEvent::LocalFileInspected(result));
        });
    }

    async fn refresh_updates(this: Rc<RefCell<Self>>, force: bool) {
        let pk = this.borrow().pk.clone();
        if let Some(client) = &pk
            && let Err(error) = client.refresh_cache(force, false).await
        {
            this.borrow().emit(BackendEvent::NoticeError(error));
        }
        catalog_sync::sync_catalog(this, force).await;
    }

    async fn search_system_packages(this: Rc<RefCell<Self>>, query: String, generation: u64) {
        let (pk, prev_tx) = {
            let mut state = this.borrow_mut();
            if generation < state.latest_search_gen {
                return;
            }
            state.latest_search_gen = generation;
            let prev = state
                .active_search_tx
                .take()
                .filter(|(prev_gen, _)| *prev_gen < generation);
            (state.pk.clone(), prev)
        };
        let Some(client) = pk else {
            let state = this.borrow();
            if generation >= state.latest_search_gen {
                state.emit(BackendEvent::SystemSearchResults {
                    generation,
                    packages: Vec::new(),
                });
            }
            return;
        };
        if let Some((_, old_path)) = prev_tx
            && let Err(error) = client.cancel_transaction(&old_path).await
        {
            tracing::debug!("could not cancel superseded search transaction: {error}");
        }
        let (path_tx, path_rx) = async_channel::bounded::<String>(1);
        let this_path = Rc::clone(&this);
        let client_for_watcher = client.clone();
        let watcher = meridian_loop::Task::start(async move {
            if let Ok(path) = path_rx.recv().await {
                let superseded = {
                    let mut state = this_path.borrow_mut();
                    if generation < state.latest_search_gen {
                        true
                    } else {
                        state.active_search_tx = Some((generation, path.clone()));
                        false
                    }
                };
                if superseded && let Err(error) = client_for_watcher.cancel_transaction(&path).await
                {
                    tracing::debug!("could not cancel late search transaction: {error}");
                }
            }
        });
        let packages = client
            .search_names(&query, Some(path_tx))
            .await
            .unwrap_or_default();
        drop(watcher);
        {
            let mut state = this.borrow_mut();
            if state
                .active_search_tx
                .as_ref()
                .is_some_and(|(active_gen, _)| *active_gen == generation)
            {
                state.active_search_tx = None;
            }
            if generation >= state.latest_search_gen {
                state.emit(BackendEvent::SystemSearchResults {
                    generation,
                    packages,
                });
            }
        }
    }

    async fn simulate_remove(
        this: Rc<RefCell<Self>>,
        app_id: Option<AppId>,
        app_name: String,
        origin: OriginKey,
    ) {
        let dependents = match &origin {
            OriginKey::Flatpak { .. } => Ok(Vec::new()),
            OriginKey::Native { package_name, .. } => {
                let pk = this.borrow().pk.clone();
                if let Some(client) = pk {
                    client.simulate_remove(package_name).await
                } else {
                    Err(BackendError::Unavailable(
                        "PackageKit is unavailable".to_owned(),
                    ))
                }
            }
        };
        let event = match dependents {
            Ok(dependent_packages) => BackendEvent::RemovalSimulated(Ok(RemovalImpact {
                origin,
                app_id,
                app_name,
                dependent_packages,
            })),
            Err(error) => BackendEvent::RemovalSimulated(Err(error)),
        };
        this.borrow().emit(event);
    }

    async fn trigger_offline_reboot(this: Rc<RefCell<Self>>) {
        let Some(pk) = this.borrow().pk.clone() else {
            this.borrow().emit(BackendEvent::OfflineRebootResult(Err(
                BackendError::Unavailable("PackageKit is unavailable".to_owned()),
            )));
            return;
        };
        let result = match pk.trigger_offline_update().await {
            Ok(()) => power::request_reboot().await,
            Err(error) => Err(error),
        };
        this.borrow()
            .emit(BackendEvent::OfflineRebootResult(result));
    }

    async fn toggle_repo(this: Rc<RefCell<Self>>, id: String, kind: RepoKind, enabled: bool) {
        let result = match kind {
            RepoKind::Flatpak(scope) => {
                meridian_loop::off_thread(move || flatpak::toggle_remote(scope, &id, enabled))
                    .await
                    .unwrap_or_else(|_| {
                        Err(BackendError::Failed("Flatpak worker failed".to_owned()))
                    })
            }
            RepoKind::Native => {
                let pk = this.borrow().pk.clone();
                if let Some(client) = pk {
                    client.set_repo_enabled(&id, enabled).await
                } else {
                    Err(BackendError::Unavailable(
                        "PackageKit is unavailable".to_owned(),
                    ))
                }
            }
        };
        if let Err(error) = result {
            this.borrow().emit(BackendEvent::NoticeError(error));
            return;
        }
        Self::reload_repos(this).await;
    }

    async fn add_flatpak_remote(
        this: Rc<RefCell<Self>>,
        name: String,
        url: String,
        scope: FlatpakScope,
    ) {
        let result = meridian_loop::off_thread(move || flatpak::add_remote(scope, &name, &url))
            .await
            .unwrap_or_else(|_| Err(BackendError::Failed("Flatpak worker failed".to_owned())));
        if let Err(error) = result {
            this.borrow().emit(BackendEvent::NoticeError(error));
            return;
        }
        Self::reload_repos(this).await;
    }

    async fn remove_flatpak_remote(this: Rc<RefCell<Self>>, name: String, scope: FlatpakScope) {
        let result = meridian_loop::off_thread(move || flatpak::remove_remote(scope, &name))
            .await
            .unwrap_or_else(|_| Err(BackendError::Failed("Flatpak worker failed".to_owned())));
        if let Err(error) = result {
            this.borrow().emit(BackendEvent::NoticeError(error));
            return;
        }
        Self::reload_repos(this).await;
    }

    async fn reload_repos(this: Rc<RefCell<Self>>) {
        let mut repos = meridian_loop::off_thread(flatpak::list_remotes)
            .await
            .unwrap_or_default();
        let pk = this.borrow().pk.clone();
        if let Some(pk) = pk {
            match pk.list_repos().await {
                Ok(native_repos) => repos.extend(native_repos),
                Err(error) => {
                    tracing::warn!("could not list system repositories: {error}");
                    this.borrow().emit(BackendEvent::NoticeError(error));
                }
            }
        }
        {
            let mut state = this.borrow_mut();
            state.cached_fingerprint = None;
            state.disk_cache_dirty = true;
            state.emit(BackendEvent::ReposUpdated(repos));
        }
        meridian_loop::spawn(catalog_sync::sync_catalog(this, true));
    }
}
