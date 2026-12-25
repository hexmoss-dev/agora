use std::path::PathBuf;

use meridian_toolkit::notifications::NotificationAction;
use thiserror::Error;

use crate::{
    backend::BackendEvent,
    model::{
        AppId, Category, FlatpakScope, LocalPackageInfo, OriginKey, RemovalImpact, RepoKind,
        SourceFilter,
    },
    settings::{AgoraPreferences, CheckInterval, FlatpakScopeSetting, PreferredSourceSetting},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RootTab {
    #[default]
    Explore,
    Installed,
    Updates,
}

impl RootTab {
    pub const fn index(self) -> usize {
        match self {
            Self::Explore => 0,
            Self::Installed => 1,
            Self::Updates => 2,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Installed,
            2 => Self::Updates,
            _ => Self::Explore,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushedPage {
    Category {
        category: Category,
        filter: SourceFilter,
    },
    AppDetails {
        app_id: AppId,
        selected_origin: Option<OriginKey>,
        screenshot_index: usize,
    },
    LocalFile {
        info: LocalPackageInfo,
        flatpak_scope: FlatpakScope,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    Sources,
    AddRemote {
        name: String,
        url: String,
        scope: FlatpakScope,
        error: Option<String>,
    },
    Preferences,
    ConfirmUninstall {
        impact: RemovalImpact,
        delete_data: bool,
    },
    ConfirmRemoveRemote {
        name: String,
        scope: FlatpakScope,
    },
    ConfirmOfflineRestart {
        count: usize,
    },
    ConfirmRemoveUnused {
        count: usize,
        bytes: u64,
    },
    Lightbox {
        app_id: AppId,
        index: usize,
    },
}

#[derive(Debug, Clone, Error)]
pub enum LaunchError {
    #[error("desktop lookup worker panicked")]
    WorkerPanicked,
    #[error("application desktop entry not found")]
    NotFound,
    #[error("{0}")]
    Failed(String),
}

#[derive(Clone)]
pub enum Message {
    Backend(BackendEvent),
    PrefsChanged(AgoraPreferences),
    NotificationAction(NotificationAction),
    SelectTab(usize),
    ToggleSearch,
    EscapeSearch,
    SearchInput(String),
    ClearSearch,
    RunSystemSearch(u64),
    SetSearchFilter(SourceFilter),
    SetInstalledFilter(SourceFilter),
    SetCategoryFilter(SourceFilter),
    OpenCategory(Category),
    OpenApp(AppId),
    OpenAppUri(String),
    OpenLocalFile(PathBuf),
    PopTo(usize),
    SelectOrigin(OriginKey),
    SelectScreenshot(usize),
    OpenLightbox(AppId, usize),
    StepLightbox(isize),
    LaunchApp(AppId),
    LaunchFinished(String, Result<(), LaunchError>),
    InstallOrigin {
        app_id: Option<AppId>,
        app_name: String,
        origin: OriginKey,
    },
    RequestRemove {
        app_id: Option<AppId>,
        app_name: String,
        origin: OriginKey,
    },
    ToggleDeleteData(bool),
    ConfirmRemove,
    CancelJob(u64),
    RefreshUpdates,
    UpdateItem(String),
    UpdateAll,
    UpdateSystemGroup,
    RequestOfflineRestart,
    ConfirmOfflineRestart,
    DismissOfflineResult,
    RequestRemoveUnusedRuntimes,
    ConfirmRemoveUnusedRuntimes,
    OpenSources,
    OpenAddRemote,
    AddRemoteName(String),
    AddRemoteUrl(String),
    AddRemoteScope(FlatpakScope),
    SubmitAddRemote,
    ToggleRepo {
        id: String,
        kind: RepoKind,
        enabled: bool,
    },
    RequestRemoveRemote {
        name: String,
        scope: FlatpakScope,
    },
    ConfirmRemoveRemote,
    SetLocalFileScope(FlatpakScope),
    InstallLocalFile,
    OpenPreferences,
    SetPreferredSource(PreferredSourceSetting),
    SetFlatpakScope(FlatpakScopeSetting),
    SetShowSystemPackages(bool),
    SetAutoCheckUpdates(bool),
    SetCheckInterval(CheckInterval),
    SetSkipMetered(bool),
    SetNativeOfflineUpdates(bool),
    OpenExternalUrl(String),
    DismissErrorBanner,
    CloseModal,
}
