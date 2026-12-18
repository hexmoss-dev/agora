use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    os::fd::AsFd,
    path::PathBuf,
    rc::Rc,
    time::Duration,
};

use gio::prelude::CancellableExt;
use meridian_desktop::apps::Watcher;

use crate::{
    backend::{
        BackendCommand, BackendEvent, BackendHandle, CatalogSnapshot,
        flatpak::{self, FlatpakAction, TransactionSpec},
        local::inspect_local_file,
        packagekit::{PackageKitClient, ProgressContext},
        power,
    },
    catalog::{
        self, appstream,
        media::{MAX_ICON_BYTES, MAX_SCREENSHOT_BYTES, MediaCache},
    },
    model::{
        ActiveJob, AppEntry, AppId, BackendAvailability, BackendError, FlatpakScope, IconSource,
        JobKind, JobPhase, LocalFileKind, LocalPackageInfo, OfflineUpdateState, OriginKey,
        PendingUpdate, RemovalImpact, RepoKind, SourceKind,
    },
};

const MAX_CONCURRENT_MEDIA_DOWNLOADS: usize = 4;
const MAX_QUEUED_MEDIA_DOWNLOADS: usize = 64;
const EXTERNAL_WATCH_DEBOUNCE: Duration = Duration::from_millis(600);

pub fn spawn_live_backend() -> BackendHandle {
    let (cmd_tx, cmd_rx) = async_channel::unbounded();
    let (evt_tx, evt_rx) = async_channel::unbounded();
    let coordinator = Rc::new(RefCell::new(LiveCoordinator::new(evt_tx)));
    start_desktop_watcher(&coordinator);

    meridian_loop::spawn(async move {
        while let Ok(command) = cmd_rx.recv().await {
            LiveCoordinator::dispatch(Rc::clone(&coordinator), command);
        }
    });

    BackendHandle::new(cmd_tx, evt_rx)
}

fn start_desktop_watcher(coordinator: &Rc<RefCell<LiveCoordinator>>) {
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
                state.native_running || !state.flatpak_cancels.is_empty()
            };
            if !busy {
                meridian_loop::spawn(LiveCoordinator::load_all(coord_for_reload, false));
            }
        });
        debounce.replace(Some(timer));
        true
    }) {
        coordinator.borrow_mut().desktop_watch = Some(source);
    }
}

enum NativeQueuedJob {
    Install {
        job_id: u64,
        target_key: String,
        app_name: String,
        package_name: String,
    },
    Remove {
        job_id: u64,
        target_key: String,
        app_name: String,
        package_name: String,
    },
    UpdatePackages {
        job_id: u64,
        target_key: String,
        title: String,
        package_ids: Vec<String>,
        only_download: bool,
    },
    InstallLocal {
        job_id: u64,
        target_key: String,
        name: String,
        path: PathBuf,
    },
}

impl NativeQueuedJob {
    fn job_id(&self) -> u64 {
        match self {
            Self::Install { job_id, .. }
            | Self::Remove { job_id, .. }
            | Self::UpdatePackages { job_id, .. }
            | Self::InstallLocal { job_id, .. } => *job_id,
        }
    }
}

struct LiveCoordinator {
    tx: async_channel::Sender<BackendEvent>,
    pk: Option<PackageKitClient>,
    native_availability: BackendAvailability,
    flatpak_availability: BackendAvailability,
    apps: Vec<AppEntry>,
    updates: Vec<PendingUpdate>,
    media: MediaCache,
    next_job_id: u64,
    flatpak_cancels: HashMap<u64, gio::Cancellable>,
    pk_tx_paths: HashMap<u64, String>,
    active_search_tx: Option<(u64, String)>,
    native_queue: VecDeque<NativeQueuedJob>,
    native_running: bool,
    media_in_flight: HashSet<(AppId, Option<usize>, bool)>,
    media_queue: VecDeque<(AppId, Option<usize>, bool)>,
    media_active_count: usize,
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
            updates: Vec::new(),
            media: MediaCache::default_location(),
            next_job_id: 1,
            flatpak_cancels: HashMap::new(),
            pk_tx_paths: HashMap::new(),
            active_search_tx: None,
            native_queue: VecDeque::new(),
            native_running: false,
            media_in_flight: HashSet::new(),
            media_queue: VecDeque::new(),
            media_active_count: 0,
            desktop_watch: None,
        }
    }

    fn alloc_job_id(&mut self) -> u64 {
        let id = self.next_job_id;
        self.next_job_id += 1;
        id
    }

    fn emit(&self, event: BackendEvent) {
        let _ = self.tx.try_send(event);
    }

    fn dispatch(this: Rc<RefCell<Self>>, command: BackendCommand) {
        match command {
            BackendCommand::LoadInitial => {
                meridian_loop::spawn(Self::load_all(this, false));
            }
            BackendCommand::RefreshUpdates { force } => {
                meridian_loop::spawn(Self::refresh_updates(this, force));
            }
            BackendCommand::SearchSystemPackages { query, generation } => {
                meridian_loop::spawn(Self::search_system_packages(this, query, generation));
            }
            BackendCommand::InstallOrigin {
                app_name, origin, ..
            } => Self::start_install(this, app_name, origin),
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
            } => Self::start_remove(this, app_id, app_name, origin, delete_data),
            BackendCommand::UpdateItem { update_id } => Self::start_single_update(this, &update_id),
            BackendCommand::UpdateAll { native_offline } => {
                Self::start_update_all(this, native_offline, false);
            }
            BackendCommand::UpdateSystemGroup { native_offline } => {
                Self::start_update_all(this, native_offline, true);
            }
            BackendCommand::TriggerOfflineReboot => {
                meridian_loop::spawn(Self::trigger_offline_reboot(this));
            }
            BackendCommand::DismissOfflineResult => Self::dismiss_offline_result(&this),
            BackendCommand::CancelJob { job_id } => Self::cancel_job(&this, job_id),
            BackendCommand::RemoveUnusedRuntimes => Self::start_remove_unused(&this),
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
            } => Self::start_install_local(this, info, flatpak_scope),
            BackendCommand::FetchMedia {
                app_id,
                screenshot_index,
                full_resolution,
            } => Self::start_fetch_media(&this, app_id, screenshot_index, full_resolution),
            BackendCommand::SyncUpdateTimer { prefs } => {
                meridian_loop::spawn(async move {
                    power::sync_update_timer(&prefs).await;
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

    async fn load_all(this: Rc<RefCell<Self>>, refresh_remote: bool) {
        let network = power::query_network_status().await;
        let pk_probe = PackageKitClient::connect().await;
        let (pk, native_availability) = match pk_probe {
            Ok(client) => (Some(client), BackendAvailability::Available),
            Err(unavailable) => (None, unavailable),
        };
        let native_ok = native_availability.is_available();

        let fp_future = meridian_loop::off_thread(move || {
            let flatpak_availability = flatpak::availability();
            let flatpak_ok = flatpak_availability.is_available();
            let records = appstream::load_pool_records(native_ok, flatpak_ok);
            let (fp_installed, runtimes, fp_repos, fp_updates) = if flatpak_ok {
                let (installed, runtimes) = flatpak::list_installed();
                let repos = flatpak::list_remotes();
                let updates = flatpak::list_updates(refresh_remote);
                (installed, runtimes, repos, updates)
            } else {
                (Vec::new(), Vec::new(), Vec::new(), Vec::new())
            };
            (
                flatpak_availability,
                records,
                fp_installed,
                runtimes,
                fp_repos,
                fp_updates,
            )
        });

        let (native_installed, native_repos, native_updates, offline_state) =
            if let Some(client) = pk.as_ref() {
                let installed = client.installed_packages().await.unwrap_or_default();
                let repos = client.list_repos().await.unwrap_or_default();
                let updates = client.list_updates(true).await.unwrap_or_default();
                let offline = client.offline_state().await;
                (installed, repos, updates, offline)
            } else {
                (
                    HashMap::new(),
                    Vec::new(),
                    Vec::new(),
                    OfflineUpdateState::None,
                )
            };

        let Ok((flatpak_availability, records, fp_installed, runtimes, mut repos, mut updates)) =
            fp_future.await
        else {
            this.borrow()
                .emit(BackendEvent::NoticeError(BackendError::Failed(
                    "Catalog worker failed".to_owned(),
                )));
            return;
        };

        let media = this.borrow().media.clone();
        let flatpak_ok = flatpak_availability.is_available();
        let merged = meridian_loop::off_thread(move || {
            let mut apps = catalog::merge_catalog(
                records,
                &fp_installed,
                &native_installed,
                native_ok,
                flatpak_ok,
            );
            hydrate_cached_media(&mut apps, &media);
            let enriched_native = enrich_native_updates(native_updates, &apps, &native_installed);
            updates.extend(enriched_native);
            repos.extend(native_repos);
            (apps, updates, repos)
        })
        .await;

        let Ok((apps, updates, repos)) = merged else {
            this.borrow()
                .emit(BackendEvent::NoticeError(BackendError::Failed(
                    "Catalog merge worker failed".to_owned(),
                )));
            return;
        };

        let now_epoch = jiff::Timestamp::now().as_second();
        let snapshot = CatalogSnapshot {
            apps: apps.clone(),
            runtimes,
            updates: updates.clone(),
            repos,
            native_availability: native_availability.clone(),
            flatpak_availability: flatpak_availability.clone(),
            offline_state,
            network_online: network.online,
            last_checked_epoch: Some(now_epoch),
        };

        {
            let mut state = this.borrow_mut();
            state.pk = pk;
            state.native_availability = native_availability;
            state.flatpak_availability = flatpak_availability;
            state.apps = apps;
            state.updates = updates;
            state.emit(BackendEvent::CatalogLoaded(Box::new(snapshot)));
        }
    }

    async fn refresh_updates(this: Rc<RefCell<Self>>, force: bool) {
        let pk = this.borrow().pk.clone();
        if let Some(client) = &pk
            && let Err(error) = client.refresh_cache(force, false).await
        {
            this.borrow().emit(BackendEvent::NoticeError(error));
        }
        Self::load_all(this, force).await;
    }

    async fn search_system_packages(this: Rc<RefCell<Self>>, query: String, generation: u64) {
        let (pk, prev_tx) = {
            let mut state = this.borrow_mut();
            let prev = state
                .active_search_tx
                .take()
                .filter(|(prev_gen, _)| *prev_gen < generation);
            (state.pk.clone(), prev)
        };
        let Some(client) = pk else {
            this.borrow().emit(BackendEvent::SystemSearchResults {
                generation,
                packages: Vec::new(),
            });
            return;
        };
        if let Some((_, old_path)) = prev_tx {
            let _ = client.cancel_transaction(&old_path).await;
        }
        let (path_tx, path_rx) = async_channel::bounded(1);
        let this_path = Rc::clone(&this);
        let watcher = meridian_loop::Task::start(async move {
            if let Ok(path) = path_rx.recv().await {
                this_path.borrow_mut().active_search_tx = Some((generation, path));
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
            state.emit(BackendEvent::SystemSearchResults {
                generation,
                packages,
            });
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

    fn start_install(this: Rc<RefCell<Self>>, app_name: String, origin: OriginKey) {
        match origin {
            OriginKey::Flatpak {
                scope,
                remote,
                ref_name,
            } => {
                let target_key = OriginKey::Flatpak {
                    scope,
                    remote: remote.clone(),
                    ref_name: ref_name.clone(),
                }
                .stable_id();
                let job_id = this.borrow_mut().alloc_job_id();
                Self::spawn_flatpak_job(
                    this,
                    TransactionSpec {
                        job_id,
                        target_key,
                        title: app_name,
                        kind: JobKind::Install,
                        scope,
                        action: FlatpakAction::Install { remote, ref_name },
                    },
                );
            }
            OriginKey::Native { package_name, repo } => {
                let target_key = OriginKey::Native {
                    package_name: package_name.clone(),
                    repo,
                }
                .stable_id();
                let job_id = this.borrow_mut().alloc_job_id();
                Self::enqueue_native_job(
                    this,
                    NativeQueuedJob::Install {
                        job_id,
                        target_key,
                        app_name,
                        package_name,
                    },
                );
            }
        }
    }

    fn start_remove(
        this: Rc<RefCell<Self>>,
        app_id: Option<AppId>,
        app_name: String,
        origin: OriginKey,
        delete_data: bool,
    ) {
        match origin {
            OriginKey::Flatpak {
                scope,
                remote,
                ref_name,
            } => {
                let target_key = OriginKey::Flatpak {
                    scope,
                    remote,
                    ref_name: ref_name.clone(),
                }
                .stable_id();
                let job_id = this.borrow_mut().alloc_job_id();
                let app_id_for_data = delete_data.then(|| app_id.map(|id| id.0)).flatten();
                Self::spawn_flatpak_job(
                    this,
                    TransactionSpec {
                        job_id,
                        target_key,
                        title: app_name,
                        kind: JobKind::Remove,
                        scope,
                        action: FlatpakAction::Uninstall {
                            ref_name,
                            app_id_for_data,
                        },
                    },
                );
            }
            OriginKey::Native { package_name, repo } => {
                let target_key = OriginKey::Native {
                    package_name: package_name.clone(),
                    repo,
                }
                .stable_id();
                let job_id = this.borrow_mut().alloc_job_id();
                Self::enqueue_native_job(
                    this,
                    NativeQueuedJob::Remove {
                        job_id,
                        target_key,
                        app_name,
                        package_name,
                    },
                );
            }
        }
    }

    fn start_single_update(this: Rc<RefCell<Self>>, update_id: &str) {
        let maybe_update = this
            .borrow()
            .updates
            .iter()
            .find(|item| item.id == update_id)
            .cloned();
        let Some(update) = maybe_update else {
            return;
        };
        match update.origin.clone() {
            OriginKey::Flatpak {
                scope, ref_name, ..
            } => {
                let job_id = this.borrow_mut().alloc_job_id();
                Self::spawn_flatpak_job(
                    this,
                    TransactionSpec {
                        job_id,
                        target_key: update.origin.stable_id(),
                        title: update.name,
                        kind: JobKind::Update,
                        scope,
                        action: FlatpakAction::UpdateRefs(vec![ref_name]),
                    },
                );
            }
            OriginKey::Native { .. } => {
                let job_id = this.borrow_mut().alloc_job_id();
                Self::enqueue_native_job(
                    this,
                    NativeQueuedJob::UpdatePackages {
                        job_id,
                        target_key: update.origin.stable_id(),
                        title: update.name,
                        package_ids: vec![update.id],
                        only_download: false,
                    },
                );
            }
        }
    }

    fn start_update_all(this: Rc<RefCell<Self>>, native_offline: bool, system_only: bool) {
        let updates = this.borrow().updates.clone();
        let mut user_refs = Vec::new();
        let mut system_refs = Vec::new();
        let mut native_ids = Vec::new();

        for update in updates {
            if system_only && update.is_app_update() {
                continue;
            }
            match update.origin {
                OriginKey::Flatpak {
                    scope: FlatpakScope::User,
                    ref_name,
                    ..
                } => user_refs.push(ref_name),
                OriginKey::Flatpak {
                    scope: FlatpakScope::System,
                    ref_name,
                    ..
                } => system_refs.push(ref_name),
                OriginKey::Native { .. } => native_ids.push(update.id),
            }
        }

        if !user_refs.is_empty() {
            let job_id = this.borrow_mut().alloc_job_id();
            Self::spawn_flatpak_job(
                Rc::clone(&this),
                TransactionSpec {
                    job_id,
                    target_key: "flatpak-updates-user".to_owned(),
                    title: "Flatpak Updates".to_owned(),
                    kind: JobKind::UpdateAll,
                    scope: FlatpakScope::User,
                    action: FlatpakAction::UpdateRefs(user_refs),
                },
            );
        }
        if !system_refs.is_empty() {
            let job_id = this.borrow_mut().alloc_job_id();
            Self::spawn_flatpak_job(
                Rc::clone(&this),
                TransactionSpec {
                    job_id,
                    target_key: "flatpak-updates-system".to_owned(),
                    title: "Flatpak System Updates".to_owned(),
                    kind: JobKind::UpdateAll,
                    scope: FlatpakScope::System,
                    action: FlatpakAction::UpdateRefs(system_refs),
                },
            );
        }
        if !native_ids.is_empty() {
            let job_id = this.borrow_mut().alloc_job_id();
            Self::enqueue_native_job(
                this,
                NativeQueuedJob::UpdatePackages {
                    job_id,
                    target_key: "system-updates".to_owned(),
                    title: "System Updates".to_owned(),
                    package_ids: native_ids,
                    only_download: native_offline,
                },
            );
        }
    }

    fn start_remove_unused(this: &Rc<RefCell<Self>>) {
        for scope in [FlatpakScope::User, FlatpakScope::System] {
            let job_id = this.borrow_mut().alloc_job_id();
            Self::spawn_flatpak_job(
                Rc::clone(this),
                TransactionSpec {
                    job_id,
                    target_key: format!("unused-{scope:?}"),
                    title: "Unused Runtimes".to_owned(),
                    kind: JobKind::RemoveUnused,
                    scope,
                    action: FlatpakAction::RemoveUnused,
                },
            );
        }
    }

    fn start_install_local(
        this: Rc<RefCell<Self>>,
        info: LocalPackageInfo,
        flatpak_scope: FlatpakScope,
    ) {
        let job_id = this.borrow_mut().alloc_job_id();
        match info.kind {
            LocalFileKind::FlatpakRef
            | LocalFileKind::FlatpakRepo
            | LocalFileKind::FlatpakBundle => {
                let target_key = format!("local:{}", info.path.display());
                let title = info.name.clone();
                Self::spawn_flatpak_job(
                    this,
                    TransactionSpec {
                        job_id,
                        target_key,
                        title,
                        kind: JobKind::InstallLocal,
                        scope: flatpak_scope,
                        action: FlatpakAction::InstallLocal(info),
                    },
                );
            }
            LocalFileKind::Rpm | LocalFileKind::Deb => {
                Self::enqueue_native_job(
                    this,
                    NativeQueuedJob::InstallLocal {
                        job_id,
                        target_key: format!("local:{}", info.path.display()),
                        name: info.name,
                        path: info.path,
                    },
                );
            }
        }
    }

    fn spawn_flatpak_job(this: Rc<RefCell<Self>>, spec: TransactionSpec) {
        let cancellable = gio::Cancellable::new();
        let job_id = spec.job_id;
        let tx = this.borrow().tx.clone();
        this.borrow_mut()
            .flatpak_cancels
            .insert(job_id, cancellable.clone());
        let _ = tx.try_send(BackendEvent::JobUpdated(ActiveJob {
            id: job_id,
            target_key: spec.target_key.clone(),
            title: spec.title.clone(),
            kind: spec.kind,
            phase: JobPhase::Downloading,
            progress: None,
            status_text: spec.title.clone(),
            allow_cancel: true,
        }));

        let tx_progress = tx.clone();
        meridian_loop::spawn(async move {
            let outcome = meridian_loop::off_thread(move || {
                flatpak::run_transaction(&spec, &cancellable, move |job| {
                    let _ = tx_progress.try_send(BackendEvent::JobUpdated(job));
                })
            })
            .await
            .unwrap_or_else(|_| Err(BackendError::Failed("Flatpak worker panicked".to_owned())));

            this.borrow_mut().flatpak_cancels.remove(&job_id);
            let _ = tx.send(BackendEvent::JobFinished { job_id, outcome }).await;
            Self::load_all(this, false).await;
        });
    }

    fn enqueue_native_job(this: Rc<RefCell<Self>>, job: NativeQueuedJob) {
        {
            let mut state = this.borrow_mut();
            let initial = queued_job_view(&job);
            state.emit(BackendEvent::JobUpdated(initial));
            state.native_queue.push_back(job);
            if state.native_running {
                return;
            }
            state.native_running = true;
        }

        meridian_loop::spawn(async move {
            loop {
                let next = this.borrow_mut().native_queue.pop_front();
                let Some(job) = next else {
                    this.borrow_mut().native_running = false;
                    break;
                };
                Self::execute_native_job(Rc::clone(&this), job).await;
            }
            Self::load_all(this, false).await;
        });
    }

    async fn execute_native_job(this: Rc<RefCell<Self>>, job: NativeQueuedJob) {
        let job_id = job.job_id();
        let pk = this.borrow().pk.clone();
        let Some(pk) = pk else {
            this.borrow().emit(BackendEvent::JobFinished {
                job_id,
                outcome: Err(BackendError::Unavailable(
                    "PackageKit is unavailable".to_owned(),
                )),
            });
            return;
        };

        let (path_tx, path_rx) = async_channel::bounded(1);
        let this_path = Rc::clone(&this);
        let path_watcher = meridian_loop::Task::start(async move {
            if let Ok(path) = path_rx.recv().await {
                this_path.borrow_mut().pk_tx_paths.insert(job_id, path);
            }
        });

        let evt_tx = this.borrow().tx.clone();
        let outcome = run_pk_queued_job(&pk, job, path_tx, evt_tx).await;

        drop(path_watcher);
        this.borrow_mut().pk_tx_paths.remove(&job_id);
        this.borrow()
            .emit(BackendEvent::JobFinished { job_id, outcome });
    }

    fn cancel_job(this: &Rc<RefCell<Self>>, job_id: u64) {
        if let Some(cancellable) = this.borrow().flatpak_cancels.get(&job_id).cloned() {
            cancellable.cancel();
            return;
        }
        {
            let mut state = this.borrow_mut();
            if let Some(pos) = state.native_queue.iter().position(|j| j.job_id() == job_id) {
                state.native_queue.remove(pos);
                state.emit(BackendEvent::JobFinished {
                    job_id,
                    outcome: Err(BackendError::Canceled),
                });
                return;
            }
        }
        let pk_cancel = {
            let state = this.borrow();
            state
                .pk
                .clone()
                .zip(state.pk_tx_paths.get(&job_id).cloned())
        };
        if let Some((pk, tx_path)) = pk_cancel {
            meridian_loop::spawn(async move {
                let _ = pk.cancel_transaction(&tx_path).await;
            });
        }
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
            repos.extend(pk.list_repos().await.unwrap_or_default());
        }
        this.borrow().emit(BackendEvent::ReposUpdated(repos));
    }

    fn start_fetch_media(
        this: &Rc<RefCell<Self>>,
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
        Self::pump_media_queue(this);
    }

    fn pump_media_queue(this: &Rc<RefCell<Self>>) {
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
                Self::pump_media_queue(&this_done);
            });
        }
    }
}

fn resolve_media_candidates(
    apps: &[AppEntry],
    app_id: &AppId,
    screenshot_index: Option<usize>,
    full_resolution: bool,
) -> Option<(Vec<(String, bool)>, u64)> {
    let app = apps.iter().find(|entry| entry.id == *app_id)?;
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

fn fetch_first_media(
    cache: &MediaCache,
    candidates: &[(String, bool)],
    max_bytes: u64,
) -> Result<(PathBuf, bool), String> {
    let mut last_error = String::from("no media URLs");
    for (url, used_full) in candidates {
        match cache.fetch(url, max_bytes) {
            Ok(path) => return Ok((path, *used_full)),
            Err(error) => last_error = format!("{url}: {error}"),
        }
    }
    Err(last_error)
}

async fn run_pk_queued_job(
    pk: &PackageKitClient,
    job: NativeQueuedJob,
    path_tx: async_channel::Sender<String>,
    evt_tx: async_channel::Sender<BackendEvent>,
) -> Result<String, BackendError> {
    let job_id = job.job_id();
    match job {
        NativeQueuedJob::Install {
            target_key,
            app_name,
            package_name,
            ..
        } => {
            let progress = make_pk_progress(
                job_id,
                target_key,
                app_name.clone(),
                JobKind::Install,
                evt_tx,
            );
            pk.install_package(&package_name, Some(path_tx), Some(progress))
                .await
                .map(|()| format!("{app_name} installed"))
        }
        NativeQueuedJob::Remove {
            target_key,
            app_name,
            package_name,
            ..
        } => {
            let progress = make_pk_progress(
                job_id,
                target_key,
                app_name.clone(),
                JobKind::Remove,
                evt_tx,
            );
            pk.remove_package(&package_name, Some(path_tx), Some(progress))
                .await
                .map(|()| format!("{app_name} uninstalled"))
        }
        NativeQueuedJob::UpdatePackages {
            target_key,
            title,
            package_ids,
            only_download,
            ..
        } => {
            let kind = if only_download {
                JobKind::PrepareOffline
            } else {
                JobKind::UpdateAll
            };
            let progress = make_pk_progress(job_id, target_key, title.clone(), kind, evt_tx);
            pk.update_packages(&package_ids, only_download, Some(path_tx), Some(progress))
                .await
                .map(|()| {
                    if only_download {
                        "System updates ready to install on restart".to_owned()
                    } else {
                        format!("{title} updated")
                    }
                })
        }
        NativeQueuedJob::InstallLocal {
            target_key,
            name,
            path,
            ..
        } => {
            let progress = make_pk_progress(
                job_id,
                target_key,
                name.clone(),
                JobKind::InstallLocal,
                evt_tx,
            );
            let path_str = path.to_string_lossy().into_owned();
            pk.install_local_file(&path_str, Some(path_tx), Some(progress))
                .await
                .map(|()| format!("{name} installed"))
        }
    }
}

fn queued_job_view(job: &NativeQueuedJob) -> ActiveJob {
    match job {
        NativeQueuedJob::Install {
            job_id,
            target_key,
            app_name,
            ..
        } => ActiveJob {
            id: *job_id,
            target_key: target_key.clone(),
            title: app_name.clone(),
            kind: JobKind::Install,
            phase: JobPhase::Queued,
            progress: None,
            status_text: app_name.clone(),
            allow_cancel: true,
        },
        NativeQueuedJob::Remove {
            job_id,
            target_key,
            app_name,
            ..
        } => ActiveJob {
            id: *job_id,
            target_key: target_key.clone(),
            title: app_name.clone(),
            kind: JobKind::Remove,
            phase: JobPhase::Queued,
            progress: None,
            status_text: app_name.clone(),
            allow_cancel: true,
        },
        NativeQueuedJob::UpdatePackages {
            job_id,
            target_key,
            title,
            only_download,
            ..
        } => ActiveJob {
            id: *job_id,
            target_key: target_key.clone(),
            title: title.clone(),
            kind: if *only_download {
                JobKind::PrepareOffline
            } else {
                JobKind::UpdateAll
            },
            phase: JobPhase::Queued,
            progress: None,
            status_text: title.clone(),
            allow_cancel: true,
        },
        NativeQueuedJob::InstallLocal {
            job_id,
            target_key,
            name,
            ..
        } => ActiveJob {
            id: *job_id,
            target_key: target_key.clone(),
            title: name.clone(),
            kind: JobKind::InstallLocal,
            phase: JobPhase::Queued,
            progress: None,
            status_text: name.clone(),
            allow_cancel: true,
        },
    }
}

fn make_pk_progress(
    job_id: u64,
    target_key: String,
    title: String,
    kind: JobKind,
    tx: async_channel::Sender<BackendEvent>,
) -> ProgressContext {
    ProgressContext {
        job_id,
        target_key,
        title,
        kind,
        on_update: Box::new(move |job| {
            let _ = tx.try_send(BackendEvent::JobUpdated(job));
        }),
    }
}

fn hydrate_cached_media(apps: &mut [AppEntry], media: &MediaCache) {
    for app in apps {
        if let IconSource::RemoteUrl(url) = &app.icon
            && let Some(path) = media.cached_path(url)
        {
            app.icon = IconSource::LocalFile(path);
        }
        for shot in &mut app.screenshots {
            if let Some(thumb) = &shot.thumbnail_url
                && let Some(path) = media.cached_path(thumb)
            {
                shot.cached_thumbnail = Some(path);
            }
            if let Some(path) = media.cached_path(&shot.full_url) {
                shot.cached_full = Some(path);
            }
        }
    }
}

fn enrich_native_updates(
    updates: Vec<PendingUpdate>,
    apps: &[AppEntry],
    native_installed: &HashMap<String, catalog::NativePackageState>,
) -> Vec<PendingUpdate> {
    let mut pkg_to_app: HashMap<&str, &AppEntry> = HashMap::new();
    for app in apps {
        for origin in &app.origins {
            if let OriginKey::Native { package_name, .. } = &origin.key
                && origin.key.source_kind() == SourceKind::Native
            {
                pkg_to_app.insert(package_name.as_str(), app);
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
