use std::{collections::HashMap, path::PathBuf, time::Duration};

use meridian_toolkit::{Display, prelude::*, settings::Settings};

use crate::{
    backend::{BackendCommand, BackendEvent, BackendHandle, CatalogSnapshot},
    catalog::media::validate_external_link,
    model::{
        APP_ID, ActiveJob, AppEntry, AppId, BackendAvailability, BackendError, Category,
        FlatpakScope, IconSource, JobPhase, LocalPackageInfo, MAX_SEARCH_APPS,
        MAX_SEARCH_SYSTEM_PACKAGES, OfflineUpdateState, OriginKey, PendingUpdate, RemovalImpact,
        RepoKind, RepoSource, RuntimeEntry, SourceFilter, SourceKind, SystemPackage,
    },
    settings::{AgoraPreferences, CheckInterval, FlatpakScopeSetting, PreferredSourceSetting},
    tr, ui,
};

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);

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
    Lightbox {
        app_id: AppId,
        index: usize,
    },
}

#[derive(Clone)]
pub enum Message {
    Backend(BackendEvent),
    PrefsChanged(AgoraPreferences),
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
    LaunchFinished(String, Result<(), String>),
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
    RemoveUnusedRuntimes,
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

pub struct Agora {
    pub(crate) sender: Sender<Message>,
    pub(crate) display: Option<Display>,
    pub(crate) backend: BackendHandle,
    pub(crate) settings: Settings,
    pub(crate) prefs: AgoraPreferences,
    pub(crate) loading: bool,
    pub(crate) checking_updates: bool,
    pub(crate) active_tab: RootTab,
    pub(crate) stack: Vec<PushedPage>,
    pub(crate) modal: ActiveModal,
    pub(crate) search_open: bool,
    pub(crate) search_query: String,
    pub(crate) search_filter: SourceFilter,
    pub(crate) installed_filter: SourceFilter,
    pub(crate) apps: Vec<AppEntry>,
    apps_by_id: HashMap<AppId, usize>,
    category_counts: Vec<(Category, usize)>,
    pub(crate) runtimes: Vec<RuntimeEntry>,
    pub(crate) updates: Vec<PendingUpdate>,
    pub(crate) repos: Vec<RepoSource>,
    pub(crate) system_search_results: Vec<SystemPackage>,
    pub(crate) system_search_loading: bool,
    pub(crate) search_generation: u64,
    search_timer: Option<Timer>,
    pub(crate) jobs: HashMap<u64, ActiveJob>,
    pub(crate) native_availability: BackendAvailability,
    pub(crate) flatpak_availability: BackendAvailability,
    pub(crate) offline_state: OfflineUpdateState,
    pub(crate) network_online: bool,
    pub(crate) last_checked_epoch: Option<i64>,
    pub(crate) error_banner: Option<String>,
    pending_app_uri: Option<String>,
    backend_sub_id: u64,
}

impl Agora {
    pub fn new(
        sender: Sender<Message>,
        display: Option<Display>,
        backend: BackendHandle,
        settings: Settings,
    ) -> Self {
        let prefs: AgoraPreferences = settings.get();
        backend.send(BackendCommand::LoadInitial);
        Self {
            sender,
            display,
            backend,
            settings,
            prefs,
            loading: true,
            checking_updates: false,
            active_tab: RootTab::Explore,
            stack: Vec::new(),
            modal: ActiveModal::None,
            search_open: false,
            search_query: String::new(),
            search_filter: SourceFilter::All,
            installed_filter: SourceFilter::All,
            apps: Vec::new(),
            apps_by_id: HashMap::new(),
            category_counts: Vec::new(),
            runtimes: Vec::new(),
            updates: Vec::new(),
            repos: Vec::new(),
            system_search_results: Vec::new(),
            system_search_loading: false,
            search_generation: 0,
            search_timer: None,
            jobs: HashMap::new(),
            native_availability: BackendAvailability::Available,
            flatpak_availability: BackendAvailability::Available,
            offline_state: OfflineUpdateState::None,
            network_online: true,
            last_checked_epoch: None,
            error_banner: None,
            pending_app_uri: None,
            backend_sub_id: 1,
        }
    }

    pub fn has_multiple_sources(&self) -> bool {
        self.native_availability.is_available() && self.flatpak_availability.is_available()
    }

    pub fn app_by_id(&self, id: &AppId) -> Option<&AppEntry> {
        let &index = self.apps_by_id.get(id)?;
        self.apps.get(index)
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn active_tab(&self) -> RootTab {
        self.active_tab
    }

    pub fn is_search_open(&self) -> bool {
        self.search_open
    }

    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    pub fn stack_depth(&self) -> usize {
        self.stack.len()
    }

    pub fn modal(&self) -> &ActiveModal {
        &self.modal
    }

    pub fn offline_state(&self) -> &OfflineUpdateState {
        &self.offline_state
    }

    pub fn has_active_jobs(&self) -> bool {
        !self.jobs.is_empty()
    }

    pub fn is_system_search_loading(&self) -> bool {
        self.system_search_loading
    }

    pub fn system_search_results(&self) -> &[SystemPackage] {
        &self.system_search_results
    }

    pub fn has_unused_runtimes(&self) -> bool {
        self.runtimes.iter().any(|rt| rt.unused)
    }

    pub fn job_for_target(&self, target_key: &str) -> Option<&ActiveJob> {
        self.jobs.values().find(|job| job.target_key == target_key)
    }

    pub fn update_for_origin(&self, origin: &OriginKey) -> Option<&PendingUpdate> {
        self.updates.iter().find(|update| update.origin == *origin)
    }

    pub fn active_jobs_sorted(&self) -> Vec<&ActiveJob> {
        let mut items: Vec<&ActiveJob> = self.jobs.values().collect();
        items.sort_by_key(|job| job.id);
        items
    }

    pub fn matching_apps(&self) -> Vec<&AppEntry> {
        let needle = self.search_query.trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        let mut scored: Vec<(u8, &AppEntry)> = self
            .apps
            .iter()
            .filter(|entry| entry.matches_filter(self.search_filter))
            .filter_map(|entry| {
                let rank = search_rank(entry, &needle)?;
                Some((rank, entry))
            })
            .collect();
        scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
        scored
            .into_iter()
            .take(MAX_SEARCH_APPS)
            .map(|(_, entry)| entry)
            .collect()
    }

    pub fn filtered_system_packages(&self) -> Vec<&SystemPackage> {
        if !self.prefs.show_system_packages
            || !self.native_availability.is_available()
            || self.search_filter == SourceFilter::Flatpak
        {
            return Vec::new();
        }
        let filter_installed = self.search_filter == SourceFilter::Installed;
        self.system_search_results
            .iter()
            .filter(|pkg| !filter_installed || pkg.installed)
            .take(MAX_SEARCH_SYSTEM_PACKAGES)
            .collect()
    }

    pub fn categories_with_apps(&self) -> &[(Category, usize)] {
        &self.category_counts
    }

    pub fn apps_in_category(&self, category: Category, filter: SourceFilter) -> Vec<&AppEntry> {
        self.apps
            .iter()
            .filter(|entry| entry.categories.contains(&category) && entry.matches_filter(filter))
            .collect()
    }

    fn apply_snapshot(&mut self, snapshot: CatalogSnapshot) {
        self.loading = false;
        self.checking_updates = false;
        self.apps = snapshot.apps;
        self.apps_by_id = self
            .apps
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.id.clone(), index))
            .collect();
        self.category_counts = compute_category_counts(&self.apps);
        self.runtimes = snapshot.runtimes;
        self.updates = snapshot.updates;
        self.repos = snapshot.repos;
        self.native_availability = snapshot.native_availability;
        self.flatpak_availability = snapshot.flatpak_availability;
        self.notify_backend_availability_once();
        self.offline_state = snapshot.offline_state;
        self.network_online = snapshot.network_online;
        self.last_checked_epoch = snapshot.last_checked_epoch;
        if let Some(pending_uri) = self.pending_app_uri.take() {
            self.open_app_uri(&pending_uri);
        }
    }

    fn handle_backend_event(&mut self, event: BackendEvent) {
        match event {
            BackendEvent::CatalogLoaded(snapshot) => self.apply_snapshot(*snapshot),
            BackendEvent::UpdatesRefreshed {
                updates,
                offline_state,
                last_checked_epoch,
            } => {
                self.checking_updates = false;
                self.updates = updates;
                self.offline_state = offline_state;
                self.last_checked_epoch = Some(last_checked_epoch);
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
                self.jobs.insert(job.id, job);
            }
            BackendEvent::JobFinished { job_id, outcome } => {
                self.jobs.remove(&job_id);
                match outcome {
                    Ok(text) => self.sender.toast(text),
                    Err(BackendError::Canceled) => {
                        self.sender.toast(tr!("toast-operation-canceled"));
                    }
                    Err(error) => self.report_error(&error),
                }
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
            } => {
                self.apply_cached_media(&app_id, screenshot_index, full_resolution, path);
            }
            BackendEvent::MediaFailed {
                app_id,
                screenshot_index,
                ..
            } => {
                self.mark_media_failed(&app_id, screenshot_index);
            }
            BackendEvent::OfflineRebootResult(Ok(())) => {
                self.modal = ActiveModal::None;
                self.sender.toast(tr!("toast-restarting-for-updates"));
            }
            BackendEvent::OfflineRebootResult(Err(error)) => {
                self.modal = ActiveModal::None;
                self.report_error(&error);
            }
            BackendEvent::NetworkOnlineChanged(online) => {
                self.network_online = online;
            }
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
        let Some(app) = self.apps.get_mut(app_index) else {
            return;
        };
        match screenshot_index {
            None => app.icon = crate::model::IconSource::LocalFile(path),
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
            && let Some(app) = self.apps.get_mut(app_index)
            && let Some(shot) = app.screenshots.get_mut(index)
            && shot.display_path().is_none()
        {
            shot.load_failed = true;
        }
    }

    fn report_error(&mut self, error: &BackendError) {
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

    fn open_app(&mut self, app_id: &AppId) {
        let preferred = SourceKind::from(self.prefs.preferred_source);
        let (selected_origin, screenshot_count, needs_remote_icon) =
            self.app_by_id(app_id).map_or((None, 0, false), |entry| {
                (
                    entry
                        .default_origin(preferred)
                        .map(|origin| origin.key.clone()),
                    entry.screenshots.len(),
                    matches!(entry.icon, IconSource::RemoteUrl(_)),
                )
            });
        self.stack.push(PushedPage::AppDetails {
            app_id: app_id.clone(),
            selected_origin,
            screenshot_index: 0,
        });
        if needs_remote_icon {
            self.backend.send(BackendCommand::FetchMedia {
                app_id: app_id.clone(),
                screenshot_index: None,
                full_resolution: false,
            });
        }
        for index in 0..screenshot_count.min(2) {
            self.backend.send(BackendCommand::FetchMedia {
                app_id: app_id.clone(),
                screenshot_index: Some(index),
                full_resolution: false,
            });
        }
    }

    fn open_app_uri(&mut self, raw: &str) {
        if self.loading {
            self.pending_app_uri = Some(raw.to_owned());
            return;
        }
        let stripped = raw
            .strip_prefix("appstream://")
            .unwrap_or(raw)
            .trim_matches('/');
        let target = AppId::normalized(stripped);
        let found = self
            .apps
            .iter()
            .find(|entry| {
                entry.id.as_str().eq_ignore_ascii_case(target.as_str())
                    || entry.launchable_desktop_id.as_deref().is_some_and(|id| {
                        AppId::normalized(id)
                            .as_str()
                            .eq_ignore_ascii_case(target.as_str())
                    })
            })
            .map(|entry| entry.id.clone());
        if let Some(app_id) = found {
            self.open_app(&app_id);
        } else {
            self.sender
                .toast(tr!("toast-app-not-found", id = target.as_str()));
        }
    }

    fn update_search_query(&mut self, next: String) {
        self.search_query = next;
        self.search_generation = self.search_generation.wrapping_add(1);
        let generation = self.search_generation;
        if self.search_query.trim().is_empty() {
            self.search_timer = None;
            self.system_search_loading = false;
            self.system_search_results.clear();
            return;
        }
        if self.prefs.show_system_packages && self.native_availability.is_available() {
            self.system_search_loading = true;
            self.search_timer = Some(
                self.sender
                    .after(SEARCH_DEBOUNCE, Message::RunSystemSearch(generation)),
            );
        }
    }

    fn change_prefs(
        &mut self,
        update: impl FnOnce(&mut AgoraPreferences) + Clone + Send + 'static,
    ) {
        let mut next = self.prefs.clone();
        update.clone()(&mut next);
        let timer_changed = next.auto_check_updates != self.prefs.auto_check_updates
            || next.check_interval != self.prefs.check_interval;
        self.prefs = next.clone();
        self.settings.change(update);
        if timer_changed {
            self.backend
                .send(BackendCommand::SyncUpdateTimer { prefs: next });
        }
    }

    fn handle_navigation(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::SelectTab(index) => {
                self.active_tab = RootTab::from_index(index);
                self.stack.clear();
                None
            }
            Message::ToggleSearch => {
                self.search_open = !self.search_open;
                if self.search_open {
                    self.stack.clear();
                    self.sender.focus("agora-search");
                } else {
                    self.update_search_query(String::new());
                }
                None
            }
            Message::EscapeSearch => {
                if self.search_query.is_empty() {
                    self.search_open = false;
                } else {
                    self.update_search_query(String::new());
                }
                None
            }
            Message::SearchInput(text) => {
                self.update_search_query(text);
                None
            }
            Message::ClearSearch => {
                self.update_search_query(String::new());
                self.sender.focus("agora-search");
                None
            }
            Message::RunSystemSearch(generation) => {
                if generation == self.search_generation && !self.search_query.trim().is_empty() {
                    self.backend.send(BackendCommand::SearchSystemPackages {
                        query: self.search_query.clone(),
                        generation,
                    });
                }
                None
            }
            Message::OpenCategory(category) => {
                self.stack.push(PushedPage::Category {
                    category,
                    filter: SourceFilter::All,
                });
                None
            }
            Message::OpenApp(app_id) => {
                self.open_app(&app_id);
                None
            }
            Message::OpenAppUri(uri) => {
                self.open_app_uri(&uri);
                None
            }
            Message::OpenLocalFile(path) => {
                self.backend.send(BackendCommand::InspectLocalFile { path });
                None
            }
            Message::PopTo(remaining) => {
                let target_pushed = remaining.saturating_sub(1);
                self.stack.truncate(target_pushed);
                None
            }
            other => Some(other),
        }
    }

    fn handle_details(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::SelectOrigin(origin) => {
                if let Some(PushedPage::AppDetails {
                    selected_origin, ..
                }) = self.stack.last_mut()
                {
                    *selected_origin = Some(origin);
                }
                None
            }
            Message::SelectScreenshot(index) => {
                if let Some(PushedPage::AppDetails {
                    app_id,
                    screenshot_index,
                    ..
                }) = self.stack.last_mut()
                {
                    *screenshot_index = index;
                    let id = app_id.clone();
                    let total = self
                        .app_by_id(&id)
                        .map_or(0, |entry| entry.screenshots.len());
                    self.backend.send(BackendCommand::FetchMedia {
                        app_id: id.clone(),
                        screenshot_index: Some(index),
                        full_resolution: false,
                    });
                    if index + 1 < total {
                        self.backend.send(BackendCommand::FetchMedia {
                            app_id: id,
                            screenshot_index: Some(index + 1),
                            full_resolution: false,
                        });
                    }
                }
                None
            }
            Message::OpenLightbox(app_id, index) => {
                self.modal = ActiveModal::Lightbox {
                    app_id: app_id.clone(),
                    index,
                };
                self.backend.send(BackendCommand::FetchMedia {
                    app_id,
                    screenshot_index: Some(index),
                    full_resolution: true,
                });
                None
            }
            Message::StepLightbox(delta) => {
                self.step_lightbox(delta);
                None
            }
            Message::LaunchApp(app_id) => {
                self.launch_installed_app(&app_id);
                None
            }
            Message::LaunchFinished(name, result) => {
                if let Err(error) = result {
                    tracing::warn!("could not launch {name}: {error}");
                    self.sender.toast(tr!("toast-launch-failed", name = name));
                }
                None
            }
            other => Some(other),
        }
    }

    fn launch_installed_app(&self, app_id: &AppId) {
        let Some(app) = self.app_by_id(app_id) else {
            return;
        };
        let desktop_id = app.desktop_launch_id().to_owned();
        let name = app.name.clone();
        let token = self
            .display
            .as_ref()
            .and_then(|display| display.activation_token(Some(app.id.as_str())));
        self.sender
            .spawn(async move {
                let outcome = launch_desktop_entry(desktop_id, token).await;
                Message::LaunchFinished(name, outcome)
            })
            .detach();
    }

    fn step_lightbox(&mut self, delta: isize) {
        let ActiveModal::Lightbox { app_id, index } = &self.modal else {
            return;
        };
        let Some(app) = self.app_by_id(app_id) else {
            return;
        };
        if app.screenshots.is_empty() {
            return;
        }
        let len = app.screenshots.len();
        let next = index
            .checked_add_signed(delta)
            .map_or(0, |val| val.min(len - 1));
        let id = app_id.clone();
        self.modal = ActiveModal::Lightbox {
            app_id: id.clone(),
            index: next,
        };
        self.backend.send(BackendCommand::FetchMedia {
            app_id: id,
            screenshot_index: Some(next),
            full_resolution: true,
        });
    }

    fn handle_jobs(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::InstallOrigin {
                app_id,
                app_name,
                origin,
            } => {
                self.backend.send(BackendCommand::InstallOrigin {
                    app_id,
                    app_name,
                    origin,
                });
                None
            }
            Message::RequestRemove {
                app_id,
                app_name,
                origin,
            } => {
                self.backend.send(BackendCommand::SimulateRemove {
                    app_id,
                    app_name,
                    origin,
                });
                None
            }
            Message::ToggleDeleteData(checked) => {
                if let ActiveModal::ConfirmUninstall { delete_data, .. } = &mut self.modal {
                    *delete_data = checked;
                }
                None
            }
            Message::ConfirmRemove => {
                if let ActiveModal::ConfirmUninstall {
                    impact,
                    delete_data,
                } = std::mem::replace(&mut self.modal, ActiveModal::None)
                {
                    self.backend.send(BackendCommand::RemoveOrigin {
                        app_id: impact.app_id,
                        app_name: impact.app_name,
                        origin: impact.origin,
                        delete_data,
                    });
                }
                None
            }
            Message::CancelJob(job_id) => {
                if let Some(job) = self.jobs.get_mut(&job_id)
                    && job.allow_cancel
                {
                    job.phase = JobPhase::Canceling;
                    self.backend.send(BackendCommand::CancelJob { job_id });
                }
                None
            }
            other => Some(other),
        }
    }

    fn handle_updates(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::RefreshUpdates => {
                self.checking_updates = true;
                self.backend
                    .send(BackendCommand::RefreshUpdates { force: true });
                None
            }
            Message::UpdateItem(update_id) => {
                self.backend.send(BackendCommand::UpdateItem { update_id });
                None
            }
            Message::UpdateAll => {
                self.backend.send(BackendCommand::UpdateAll {
                    native_offline: self.prefs.native_offline_updates,
                });
                None
            }
            Message::UpdateSystemGroup => {
                self.backend.send(BackendCommand::UpdateSystemGroup {
                    native_offline: self.prefs.native_offline_updates,
                });
                None
            }
            Message::RequestOfflineRestart => {
                if let OfflineUpdateState::Prepared { count } = self.offline_state {
                    self.modal = ActiveModal::ConfirmOfflineRestart { count };
                }
                None
            }
            Message::ConfirmOfflineRestart => {
                self.backend.send(BackendCommand::TriggerOfflineReboot);
                None
            }
            Message::DismissOfflineResult => {
                self.offline_state = OfflineUpdateState::None;
                self.backend.send(BackendCommand::DismissOfflineResult);
                None
            }
            Message::RemoveUnusedRuntimes => {
                self.backend.send(BackendCommand::RemoveUnusedRuntimes);
                None
            }
            other => Some(other),
        }
    }

    fn handle_sources(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::OpenSources => {
                self.modal = ActiveModal::Sources;
                None
            }
            Message::OpenAddRemote => {
                self.modal = ActiveModal::AddRemote {
                    name: String::new(),
                    url: String::new(),
                    scope: FlatpakScope::from(self.prefs.flatpak_scope),
                    error: None,
                };
                None
            }
            Message::AddRemoteName(value) => {
                if let ActiveModal::AddRemote { name, error, .. } = &mut self.modal {
                    *name = value;
                    *error = None;
                }
                None
            }
            Message::AddRemoteUrl(value) => {
                if let ActiveModal::AddRemote { url, error, .. } = &mut self.modal {
                    *url = value;
                    *error = None;
                }
                None
            }
            Message::AddRemoteScope(next_scope) => {
                if let ActiveModal::AddRemote { scope, .. } = &mut self.modal {
                    *scope = next_scope;
                }
                None
            }
            Message::SubmitAddRemote => {
                if let ActiveModal::AddRemote {
                    name, url, scope, ..
                } = &self.modal
                {
                    self.backend.send(BackendCommand::AddFlatpakRemote {
                        name: name.clone(),
                        url: url.clone(),
                        scope: *scope,
                    });
                }
                None
            }
            Message::ToggleRepo { id, kind, enabled } => {
                self.backend
                    .send(BackendCommand::ToggleRepo { id, kind, enabled });
                None
            }
            Message::RequestRemoveRemote { name, scope } => {
                self.modal = ActiveModal::ConfirmRemoveRemote { name, scope };
                None
            }
            Message::ConfirmRemoveRemote => {
                if let ActiveModal::ConfirmRemoveRemote { name, scope } =
                    std::mem::replace(&mut self.modal, ActiveModal::Sources)
                {
                    self.backend
                        .send(BackendCommand::RemoveFlatpakRemote { name, scope });
                }
                None
            }
            other => Some(other),
        }
    }

    fn handle_prefs_and_misc(&mut self, message: Message) {
        match message {
            Message::Backend(event) => self.handle_backend_event(event),
            Message::PrefsChanged(prefs) => self.prefs = prefs,
            Message::SetSearchFilter(filter) => self.search_filter = filter,
            Message::SetInstalledFilter(filter) => self.installed_filter = filter,
            Message::SetCategoryFilter(filter) => {
                if let Some(PushedPage::Category {
                    filter: current, ..
                }) = self.stack.last_mut()
                {
                    *current = filter;
                }
            }
            Message::SetLocalFileScope(scope) => {
                if let Some(PushedPage::LocalFile { flatpak_scope, .. }) = self.stack.last_mut() {
                    *flatpak_scope = scope;
                }
            }
            Message::InstallLocalFile => {
                if let Some(PushedPage::LocalFile {
                    info,
                    flatpak_scope,
                }) = self.stack.last().cloned()
                {
                    self.backend.send(BackendCommand::InstallLocalFile {
                        info,
                        flatpak_scope,
                    });
                }
            }
            Message::OpenPreferences => self.modal = ActiveModal::Preferences,
            Message::SetPreferredSource(source) => {
                self.change_prefs(move |prefs| prefs.preferred_source = source);
            }
            Message::SetFlatpakScope(scope) => {
                self.change_prefs(move |prefs| prefs.flatpak_scope = scope);
            }
            Message::SetShowSystemPackages(show) => {
                self.change_prefs(move |prefs| prefs.show_system_packages = show);
            }
            Message::SetAutoCheckUpdates(enabled) => {
                self.change_prefs(move |prefs| prefs.auto_check_updates = enabled);
            }
            Message::SetCheckInterval(interval) => {
                self.change_prefs(move |prefs| prefs.check_interval = interval);
            }
            Message::SetSkipMetered(skip) => {
                self.change_prefs(move |prefs| prefs.skip_metered_connections = skip);
            }
            Message::SetNativeOfflineUpdates(offline) => {
                self.change_prefs(move |prefs| prefs.native_offline_updates = offline);
            }
            Message::OpenExternalUrl(url) => {
                if let Some(safe_url) = validate_external_link(&url) {
                    self.sender.open(safe_url);
                } else {
                    tracing::warn!("blocked non-http external link: {url}");
                    self.sender.toast(tr!("toast-invalid-link"));
                }
            }
            Message::DismissErrorBanner => self.error_banner = None,
            Message::CloseModal => self.modal = ActiveModal::None,
            _ => {}
        }
    }
}

impl App for Agora {
    type Message = Message;

    fn update(&mut self, message: Message) {
        let Some(message) = self.handle_navigation(message) else {
            return;
        };
        let Some(message) = self.handle_details(message) else {
            return;
        };
        let Some(message) = self.handle_jobs(message) else {
            return;
        };
        let Some(message) = self.handle_updates(message) else {
            return;
        };
        let Some(message) = self.handle_sources(message) else {
            return;
        };
        self.handle_prefs_and_misc(message);
    }

    fn body(&self, cx: &Context) -> Body<Message> {
        ui::build_body(self, cx)
    }

    fn subscriptions(&self, _cx: &Context) -> Vec<Subscription<Message>> {
        let key = BackendEventsKey {
            id: self.backend_sub_id,
            rx: self.backend.events(),
        };
        let backend_sub = Subscription::new(key, listen_backend_events);
        let prefs_sub = self
            .settings
            .followed::<AgoraPreferences>()
            .map(Message::PrefsChanged);
        vec![backend_sub, prefs_sub]
    }
}

#[derive(Clone)]
struct BackendEventsKey {
    id: u64,
    rx: async_channel::Receiver<BackendEvent>,
}

impl PartialEq for BackendEventsKey {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

fn listen_backend_events(key: BackendEventsKey, sender: Sender<Message>) -> meridian_loop::Task {
    meridian_loop::Task::start(async move {
        while let Ok(event) = key.rx.recv().await {
            sender.send(Message::Backend(event));
        }
    })
}

pub fn default_settings() -> Settings {
    Settings::of(APP_ID)
}

fn compute_category_counts(apps: &[AppEntry]) -> Vec<(Category, usize)> {
    let mut counts = [0_usize; Category::ALL.len()];
    for entry in apps {
        for category in &entry.categories {
            if let Some(pos) = Category::ALL.iter().position(|item| item == category) {
                counts[pos] += 1;
            }
        }
    }
    Category::ALL
        .into_iter()
        .zip(counts)
        .filter(|(_, count)| *count > 0)
        .collect()
}

async fn launch_desktop_entry(desktop_id: String, token: Option<String>) -> Result<(), String> {
    let entry = meridian_loop::off_thread(move || meridian_desktop::apps::find(&desktop_id))
        .await
        .map_err(|_| "desktop lookup worker panicked".to_owned())?
        .ok_or_else(|| "application desktop entry not found".to_owned())?;
    let bus = meridian_loop::bus::session().await.ok();
    let launch_cfg = meridian_desktop::launch::Launch {
        token,
        bus: bus.as_ref(),
        scope: true,
        ..meridian_desktop::launch::Launch::default()
    };
    meridian_desktop::launch::launch(&entry, &[], &launch_cfg)
        .await
        .map(drop)
        .map_err(|err| err.to_string())
}

fn search_rank(entry: &AppEntry, needle: &str) -> Option<u8> {
    let name = entry.name.to_lowercase();
    if name == needle {
        return Some(0);
    }
    if name.starts_with(needle) {
        return Some(1);
    }
    if name.contains(needle) {
        return Some(2);
    }
    if entry.summary.to_lowercase().contains(needle) {
        return Some(3);
    }
    if entry.id.as_str().to_lowercase().contains(needle) {
        return Some(4);
    }
    entry
        .developer
        .as_deref()
        .is_some_and(|dev| dev.to_lowercase().contains(needle))
        .then_some(5)
}
