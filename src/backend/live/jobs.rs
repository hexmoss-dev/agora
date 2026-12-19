use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::{
    backend::{
        BackendEvent,
        flatpak::{FlatpakAction, TransactionSpec},
        flatpak_worker,
        packagekit::{PackageKitClient, ProgressContext},
    },
    model::{
        ActiveJob, AppId, BackendError, FlatpakScope, JobKind, JobPhase, LocalFileKind,
        LocalPackageInfo, OriginKey,
    },
    tr,
};

use super::{LiveCoordinator, catalog_sync::sync_catalog};

pub(super) enum NativeQueuedJob {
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
    pub(super) const fn job_id(&self) -> u64 {
        match self {
            Self::Install { job_id, .. }
            | Self::Remove { job_id, .. }
            | Self::UpdatePackages { job_id, .. }
            | Self::InstallLocal { job_id, .. } => *job_id,
        }
    }
}

pub(super) fn start_install(
    this: Rc<RefCell<LiveCoordinator>>,
    app_name: String,
    origin: OriginKey,
) {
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
            enqueue_flatpak_job(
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
            enqueue_native_job(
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

pub(super) fn start_remove(
    this: Rc<RefCell<LiveCoordinator>>,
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
            enqueue_flatpak_job(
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
            enqueue_native_job(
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

pub(super) fn start_single_update(
    this: Rc<RefCell<LiveCoordinator>>,
    update_id: &str,
    native_offline: bool,
) {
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
            enqueue_flatpak_job(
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
            enqueue_native_job(
                this,
                NativeQueuedJob::UpdatePackages {
                    job_id,
                    target_key: update.origin.stable_id(),
                    title: update.name,
                    package_ids: vec![update.id],
                    only_download: native_offline,
                },
            );
        }
    }
}

pub(super) fn start_update_all(
    this: Rc<RefCell<LiveCoordinator>>,
    native_offline: bool,
    system_only: bool,
) {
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
        enqueue_flatpak_job(
            Rc::clone(&this),
            TransactionSpec {
                job_id,
                target_key: "flatpak-updates-user".to_owned(),
                title: tr!("job-flatpak-updates"),
                kind: JobKind::UpdateAll,
                scope: FlatpakScope::User,
                action: FlatpakAction::UpdateRefs(user_refs),
            },
        );
    }
    if !system_refs.is_empty() {
        let job_id = this.borrow_mut().alloc_job_id();
        enqueue_flatpak_job(
            Rc::clone(&this),
            TransactionSpec {
                job_id,
                target_key: "flatpak-updates-system".to_owned(),
                title: tr!("job-flatpak-system-updates"),
                kind: JobKind::UpdateAll,
                scope: FlatpakScope::System,
                action: FlatpakAction::UpdateRefs(system_refs),
            },
        );
    }
    if !native_ids.is_empty() {
        let job_id = this.borrow_mut().alloc_job_id();
        enqueue_native_job(
            this,
            NativeQueuedJob::UpdatePackages {
                job_id,
                target_key: "system-updates".to_owned(),
                title: tr!("updates-system-group"),
                package_ids: native_ids,
                only_download: native_offline,
            },
        );
    }
}

pub(super) fn start_remove_unused(this: &Rc<RefCell<LiveCoordinator>>) {
    let scopes: Vec<FlatpakScope> = {
        let state = this.borrow();
        [FlatpakScope::User, FlatpakScope::System]
            .into_iter()
            .filter(|scope| {
                state
                    .runtimes
                    .iter()
                    .any(|rt| rt.unused && rt.scope == *scope)
            })
            .collect()
    };
    for scope in scopes {
        let job_id = this.borrow_mut().alloc_job_id();
        enqueue_flatpak_job(
            Rc::clone(this),
            TransactionSpec {
                job_id,
                target_key: format!("unused-{scope:?}"),
                title: tr!("job-unused-runtimes"),
                kind: JobKind::RemoveUnused,
                scope,
                action: FlatpakAction::RemoveUnused,
            },
        );
    }
}

pub(super) fn start_install_local(
    this: Rc<RefCell<LiveCoordinator>>,
    info: LocalPackageInfo,
    flatpak_scope: FlatpakScope,
) {
    let job_id = this.borrow_mut().alloc_job_id();
    let target_key = format!("local:{}", info.path.display());
    match info.kind {
        LocalFileKind::FlatpakRef | LocalFileKind::FlatpakRepo | LocalFileKind::FlatpakBundle => {
            let title = info.name.clone();
            enqueue_flatpak_job(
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
            enqueue_native_job(
                this,
                NativeQueuedJob::InstallLocal {
                    job_id,
                    target_key,
                    name: info.name,
                    path: info.path,
                },
            );
        }
    }
}

fn enqueue_flatpak_job(this: Rc<RefCell<LiveCoordinator>>, spec: TransactionSpec) {
    let scope = spec.scope;
    {
        let mut state = this.borrow_mut();
        state.emit(BackendEvent::JobUpdated(ActiveJob {
            id: spec.job_id,
            target_key: spec.target_key.clone(),
            title: spec.title.clone(),
            kind: spec.kind,
            phase: JobPhase::Queued,
            progress: None,
            status_text: spec.title.clone(),
            allow_cancel: true,
        }));
        let (queue, running) = state.flatpak_queue_mut(scope);
        queue.push_back(spec);
        if *running {
            return;
        }
        *running = true;
    }

    meridian_loop::spawn(async move {
        let mut maybe_mutated = false;
        loop {
            let next = {
                let mut state = this.borrow_mut();
                let (queue, running) = state.flatpak_queue_mut(scope);
                let item = queue.pop_front();
                if item.is_none() {
                    *running = false;
                }
                item
            };
            let Some(spec) = next else {
                break;
            };
            maybe_mutated |= execute_flatpak_job(Rc::clone(&this), spec).await;
        }
        if maybe_mutated {
            this.borrow_mut().disk_cache_dirty = true;
            sync_catalog(this, false).await;
        }
    });
}

async fn execute_flatpak_job(this: Rc<RefCell<LiveCoordinator>>, spec: TransactionSpec) -> bool {
    let job_id = spec.job_id;
    let (worker, runner) = flatpak_worker::spawn_transaction_worker(&spec);
    let tx = {
        let mut state = this.borrow_mut();
        state.flatpak_workers.insert(job_id, Arc::clone(&worker));
        state.emit(BackendEvent::JobUpdated(ActiveJob {
            id: job_id,
            target_key: spec.target_key.clone(),
            title: spec.title.clone(),
            kind: spec.kind,
            phase: JobPhase::Downloading,
            progress: None,
            status_text: spec.title.clone(),
            allow_cancel: true,
        }));
        state.tx.clone()
    };

    let tx_progress = tx.clone();
    let worker_for_cb = Arc::clone(&worker);
    let outcome = meridian_loop::off_thread(move || {
        runner(Box::new(move |job| {
            if !worker_for_cb.is_canceled() {
                let _ = tx_progress.try_send(BackendEvent::JobUpdated(job));
            }
        }))
    })
    .await
    .unwrap_or_else(|_| Err(BackendError::Failed("Flatpak worker panicked".to_owned())));

    let mutated = outcome_may_have_mutated(&outcome);
    this.borrow_mut().flatpak_workers.remove(&job_id);
    let _ = tx.send(BackendEvent::JobFinished { job_id, outcome }).await;
    mutated
}

fn enqueue_native_job(this: Rc<RefCell<LiveCoordinator>>, job: NativeQueuedJob) {
    {
        let mut state = this.borrow_mut();
        state.emit(BackendEvent::JobUpdated(queued_job_view(&job)));
        state.native_queue.push_back(job);
        if state.native_running {
            return;
        }
        state.native_running = true;
    }

    meridian_loop::spawn(async move {
        let mut maybe_mutated = false;
        loop {
            let next = this.borrow_mut().native_queue.pop_front();
            let Some(job) = next else {
                this.borrow_mut().native_running = false;
                break;
            };
            maybe_mutated |= execute_native_job(Rc::clone(&this), job).await;
        }
        if maybe_mutated {
            this.borrow_mut().disk_cache_dirty = true;
            sync_catalog(this, false).await;
        }
    });
}

async fn execute_native_job(this: Rc<RefCell<LiveCoordinator>>, job: NativeQueuedJob) -> bool {
    let job_id = job.job_id();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let pk = {
        let mut state = this.borrow_mut();
        state.active_native_job = Some(job_id);
        state
            .native_cancels
            .insert(job_id, Arc::clone(&cancel_flag));
        state.pk.clone()
    };
    let Some(pk) = pk else {
        let mut state = this.borrow_mut();
        state.active_native_job = None;
        state.native_cancels.remove(&job_id);
        state.pending_pk_cancels.remove(&job_id);
        state.emit(BackendEvent::JobFinished {
            job_id,
            outcome: Err(BackendError::Unavailable(
                "PackageKit is unavailable".to_owned(),
            )),
        });
        return false;
    };

    let (path_tx, path_rx) = async_channel::bounded::<String>(1);
    let this_path = Rc::clone(&this);
    let pk_for_cancel = pk.clone();
    let path_watcher = meridian_loop::Task::start(async move {
        if let Ok(path) = path_rx.recv().await {
            let cancel_now = {
                let mut state = this_path.borrow_mut();
                state.pk_tx_paths.insert(job_id, path.clone());
                state.pending_pk_cancels.remove(&job_id)
            };
            if cancel_now && let Err(error) = pk_for_cancel.cancel_transaction(&path).await {
                tracing::debug!("deferred PackageKit cancel failed: {error}");
            }
        }
    });

    let evt_tx = this.borrow().tx.clone();
    let outcome = run_pk_queued_job(&pk, job, path_tx, evt_tx, cancel_flag).await;

    drop(path_watcher);
    let mutated = outcome_may_have_mutated(&outcome);
    let mut state = this.borrow_mut();
    state.active_native_job = None;
    state.native_cancels.remove(&job_id);
    state.pk_tx_paths.remove(&job_id);
    state.pending_pk_cancels.remove(&job_id);
    state.emit(BackendEvent::JobFinished { job_id, outcome });
    mutated
}

const fn outcome_may_have_mutated(outcome: &Result<String, BackendError>) -> bool {
    !matches!(
        outcome,
        Err(BackendError::AuthorizationDenied
            | BackendError::Unavailable(_)
            | BackendError::NotFound(_)
            | BackendError::InvalidInput(_))
    )
}

pub(super) fn cancel_job(this: &Rc<RefCell<LiveCoordinator>>, job_id: u64) {
    if let Some(worker) = this.borrow().flatpak_workers.get(&job_id).cloned() {
        worker.cancel();
        return;
    }
    {
        let mut state = this.borrow_mut();
        for scope in [FlatpakScope::User, FlatpakScope::System] {
            let (queue, _) = state.flatpak_queue_mut(scope);
            if let Some(pos) = queue.iter().position(|spec| spec.job_id == job_id) {
                queue.remove(pos);
                state.emit(BackendEvent::JobFinished {
                    job_id,
                    outcome: Err(BackendError::Canceled),
                });
                return;
            }
        }
        if let Some(pos) = state.native_queue.iter().position(|j| j.job_id() == job_id) {
            state.native_queue.remove(pos);
            state.emit(BackendEvent::JobFinished {
                job_id,
                outcome: Err(BackendError::Canceled),
            });
            return;
        }
        if let Some(flag) = state.native_cancels.get(&job_id) {
            flag.store(true, Ordering::SeqCst);
        }
        if state.active_native_job == Some(job_id) && !state.pk_tx_paths.contains_key(&job_id) {
            state.pending_pk_cancels.insert(job_id);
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
            if let Err(error) = pk.cancel_transaction(&tx_path).await {
                tracing::debug!("PackageKit cancel_transaction failed: {error}");
            }
        });
    }
}

async fn run_pk_queued_job(
    pk: &PackageKitClient,
    job: NativeQueuedJob,
    path_tx: async_channel::Sender<String>,
    evt_tx: async_channel::Sender<BackendEvent>,
    canceled: Arc<AtomicBool>,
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
                canceled,
                evt_tx,
            );
            pk.install_package(&package_name, Some(path_tx), Some(progress))
                .await
                .map(|()| tr!("toast-installed", name = app_name.as_str()))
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
                canceled,
                evt_tx,
            );
            pk.remove_package(&package_name, Some(path_tx), Some(progress))
                .await
                .map(|()| tr!("toast-uninstalled", name = app_name.as_str()))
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
            let progress =
                make_pk_progress(job_id, target_key, title.clone(), kind, canceled, evt_tx);
            pk.update_packages(&package_ids, only_download, Some(path_tx), Some(progress))
                .await
                .map(|()| {
                    if only_download {
                        tr!("toast-offline-ready")
                    } else {
                        tr!("toast-updated", name = title.as_str())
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
                canceled,
                evt_tx,
            );
            let path_str = path.to_string_lossy().into_owned();
            pk.install_local_file(&path_str, Some(path_tx), Some(progress))
                .await
                .map(|()| tr!("toast-installed", name = name.as_str()))
        }
    }
}

fn queued_job_view(job: &NativeQueuedJob) -> ActiveJob {
    let (id, target_key, title, kind) = match job {
        NativeQueuedJob::Install {
            job_id,
            target_key,
            app_name,
            ..
        } => (
            *job_id,
            target_key.clone(),
            app_name.clone(),
            JobKind::Install,
        ),
        NativeQueuedJob::Remove {
            job_id,
            target_key,
            app_name,
            ..
        } => (
            *job_id,
            target_key.clone(),
            app_name.clone(),
            JobKind::Remove,
        ),
        NativeQueuedJob::UpdatePackages {
            job_id,
            target_key,
            title,
            only_download,
            ..
        } => (
            *job_id,
            target_key.clone(),
            title.clone(),
            if *only_download {
                JobKind::PrepareOffline
            } else {
                JobKind::UpdateAll
            },
        ),
        NativeQueuedJob::InstallLocal {
            job_id,
            target_key,
            name,
            ..
        } => (
            *job_id,
            target_key.clone(),
            name.clone(),
            JobKind::InstallLocal,
        ),
    };
    ActiveJob {
        id,
        target_key,
        status_text: title.clone(),
        title,
        kind,
        phase: JobPhase::Queued,
        progress: None,
        allow_cancel: true,
    }
}

fn make_pk_progress(
    job_id: u64,
    target_key: String,
    title: String,
    kind: JobKind,
    canceled: Arc<AtomicBool>,
    tx: async_channel::Sender<BackendEvent>,
) -> ProgressContext {
    ProgressContext {
        job_id,
        target_key,
        title,
        kind,
        canceled,
        on_update: Box::new(move |job| {
            let _ = tx.try_send(BackendEvent::JobUpdated(job));
        }),
    }
}
