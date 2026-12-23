#[cfg(any(test, feature = "demo"))]
pub mod fake;
pub mod flatpak;
pub mod flatpak_dl;
pub mod flatpak_worker;
pub mod live;
pub mod local;
pub mod packagekit;
pub mod permissions;
pub mod power;

use std::{path::PathBuf, rc::Rc, sync::Arc};

use crate::{
    model::{
        ActiveJob, AppEntry, AppId, BackendAvailability, BackendError, FlatpakScope,
        LocalPackageInfo, OfflineUpdateState, OriginKey, PendingUpdate, PermissionItem,
        RemovalImpact, RepoKind, RepoSource, RuntimeEntry, SystemPackage,
    },
    settings::AgoraPreferences,
};

#[derive(Debug, Clone)]
pub enum BackendCommand {
    LoadInitial,
    RefreshUpdates {
        force: bool,
    },
    SearchSystemPackages {
        query: String,
        generation: u64,
    },
    InstallOrigin {
        app_id: Option<AppId>,
        app_name: String,
        origin: OriginKey,
    },
    SimulateRemove {
        app_id: Option<AppId>,
        app_name: String,
        origin: OriginKey,
    },
    RemoveOrigin {
        app_id: Option<AppId>,
        app_name: String,
        origin: OriginKey,
        delete_data: bool,
    },
    UpdateItem {
        update_id: String,
        native_offline: bool,
    },
    UpdateAll {
        native_offline: bool,
    },
    UpdateSystemGroup {
        native_offline: bool,
    },
    TriggerOfflineReboot,
    DismissOfflineResult,
    CancelJob {
        job_id: u64,
    },
    RemoveUnusedRuntimes,
    ToggleRepo {
        id: String,
        kind: RepoKind,
        enabled: bool,
    },
    AddFlatpakRemote {
        name: String,
        url: String,
        scope: FlatpakScope,
    },
    RemoveFlatpakRemote {
        name: String,
        scope: FlatpakScope,
    },
    InspectLocalFile {
        path: PathBuf,
    },
    InstallLocalFile {
        info: LocalPackageInfo,
        flatpak_scope: FlatpakScope,
    },
    FetchMedia {
        app_id: AppId,
        screenshot_index: Option<usize>,
        full_resolution: bool,
    },
    FetchPermissions {
        app_id: AppId,
        origin: OriginKey,
        installed: bool,
    },
    SyncUpdateTimer {
        prefs: AgoraPreferences,
    },
    ReconcileUpdateTimer {
        prefs: AgoraPreferences,
    },
}

#[derive(Debug, Clone)]
pub struct CatalogSnapshot {
    pub apps: Vec<Arc<AppEntry>>,
    pub runtimes: Vec<RuntimeEntry>,
    pub updates: Vec<PendingUpdate>,
    pub repos: Vec<RepoSource>,
    pub native_availability: BackendAvailability,
    pub flatpak_availability: BackendAvailability,
    pub offline_state: OfflineUpdateState,
    pub network_online: bool,
    pub last_checked_epoch: Option<i64>,
}

#[derive(Debug, Clone)]
pub enum BackendEvent {
    CatalogLoaded(Box<CatalogSnapshot>),
    CatalogLoadFailed(BackendError),
    UpdatesCheckStarted,
    UpdatesCheckFailed(BackendError),
    UpdatesRefreshed {
        updates: Vec<PendingUpdate>,
        offline_state: OfflineUpdateState,
        last_checked_epoch: i64,
    },
    RuntimesUpdated(Vec<RuntimeEntry>),
    SystemSearchResults {
        generation: u64,
        packages: Vec<SystemPackage>,
    },
    RemovalSimulated(Result<RemovalImpact, BackendError>),
    JobUpdated(ActiveJob),
    JobFinished {
        job_id: u64,
        outcome: Result<String, BackendError>,
    },
    ReposUpdated(Vec<RepoSource>),
    LocalFileInspected(Result<LocalPackageInfo, BackendError>),
    MediaCached {
        app_id: AppId,
        screenshot_index: Option<usize>,
        full_resolution: bool,
        path: PathBuf,
    },
    MediaFailed {
        app_id: AppId,
        screenshot_index: Option<usize>,
        full_resolution: bool,
    },
    PermissionsLoaded {
        app_id: AppId,
        origin: OriginKey,
        permissions: Option<Vec<PermissionItem>>,
    },
    OfflineRebootResult(Result<(), BackendError>),
    NoticeError(BackendError),
    NetworkOnlineChanged(bool),
}

#[derive(Clone)]
pub struct BackendHandle {
    commands: async_channel::Sender<BackendCommand>,
    events: Rc<async_channel::Receiver<BackendEvent>>,
}

impl BackendHandle {
    pub fn new(
        commands: async_channel::Sender<BackendCommand>,
        events: async_channel::Receiver<BackendEvent>,
    ) -> Self {
        Self {
            commands,
            events: Rc::new(events),
        }
    }

    pub fn send(&self, command: BackendCommand) {
        if let Err(error) = self.commands.try_send(command) {
            tracing::warn!("backend command dropped: {error}");
        }
    }

    pub fn events(&self) -> async_channel::Receiver<BackendEvent> {
        (*self.events).clone()
    }
}
