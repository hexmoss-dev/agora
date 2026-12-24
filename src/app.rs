mod events;
mod launch;
mod message;

use std::{collections::HashMap, sync::Arc, time::Duration};

use meridian_toolkit::{
    Display,
    notifications::{Notification, Notifier},
    prelude::*,
    settings::Settings,
};

pub use message::{ActiveModal, LaunchError, Message, PushedPage, RootTab};

use crate::{
    backend::{BackendCommand, BackendHandle},
    catalog::media::validate_external_link,
    model::{
        APP_ID, ActiveJob, AppEntry, AppId, BackendAvailability, Category, FlatpakScope,
        IconSource, JobKind, JobPhase, MAX_SEARCH_SYSTEM_PACKAGES, OfflineUpdateState, OriginKey,
        PendingUpdate, RepoSource, RuntimeEntry, SourceFilter, SourceKind, SystemPackage,
    },
    settings::AgoraPreferences,
    tr, ui,
};

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);

pub struct Agora {
    pub(crate) sender: Sender<Message>,
    pub(crate) display: Option<Display>,
    pub(crate) backend: BackendHandle,
    pub(crate) settings: Settings,
    pub(crate) prefs: AgoraPreferences,
    pub(crate) loading: bool,
    pub(crate) checking_updates: bool,
    pub(crate) updates_check_failed: bool,
    pub(crate) active_tab: RootTab,
    pub(crate) stack: Vec<PushedPage>,
    pub(crate) modal: ActiveModal,
    pub(crate) search_open: bool,
    pub(crate) search_query: String,
    pub(crate) search_filter: SourceFilter,
    pub(crate) installed_filter: SourceFilter,
    pub(crate) apps: Vec<Arc<AppEntry>>,
    apps_by_id: HashMap<AppId, usize>,
    featured_apps: Arc<[Arc<AppEntry>]>,
    category_counts: Arc<[(Category, usize)]>,
    category_apps: [Arc<[Arc<AppEntry>]>; Category::ALL.len()],
    more_apps: Arc<[Arc<AppEntry>]>,
    installed_apps: Arc<[Arc<AppEntry>]>,
    search_index: Vec<launch::SearchDoc>,
    matched_app_indices: Vec<usize>,
    catalog_rev: u64,
    runtimes_rev: u64,
    updates_rev: u64,
    permissions_rev: u64,
    jobs_rev: u64,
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
    pub(crate) backend_sub_id: u64,
    pub(crate) notifier: Option<Notifier>,
    pub(crate) last_notification: Option<Notification>,
    pub(crate) offline_prepared_notified: bool,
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
        backend.send(BackendCommand::ReconcileUpdateTimer {
            prefs: prefs.clone(),
        });
        let notifier = display
            .is_some()
            .then(|| Notifier::new(APP_ID, tr!("app-title")));
        Self {
            sender,
            display,
            backend,
            settings,
            prefs,
            loading: true,
            checking_updates: false,
            updates_check_failed: false,
            active_tab: RootTab::Explore,
            stack: Vec::new(),
            modal: ActiveModal::None,
            search_open: false,
            search_query: String::new(),
            search_filter: SourceFilter::All,
            installed_filter: SourceFilter::All,
            apps: Vec::new(),
            apps_by_id: HashMap::new(),
            featured_apps: Arc::from([]),
            category_counts: Arc::from([]),
            category_apps: std::array::from_fn(|_| Arc::from([])),
            more_apps: Arc::from([]),
            installed_apps: Arc::from([]),
            search_index: Vec::new(),
            matched_app_indices: Vec::new(),
            catalog_rev: 0,
            runtimes_rev: 0,
            updates_rev: 0,
            permissions_rev: 0,
            jobs_rev: 0,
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
            notifier,
            last_notification: None,
            offline_prepared_notified: false,
        }
    }

    pub const fn has_multiple_sources(&self) -> bool {
        self.native_availability.is_available() && self.flatpak_availability.is_available()
    }

    pub fn app_by_id(&self, id: &AppId) -> Option<&AppEntry> {
        let &index = self.apps_by_id.get(id)?;
        self.apps.get(index).map(Arc::as_ref)
    }

    pub fn app_arc_by_id(&self, id: &AppId) -> Option<Arc<AppEntry>> {
        let &index = self.apps_by_id.get(id)?;
        self.apps.get(index).cloned()
    }

    pub const fn is_loading(&self) -> bool {
        self.loading
    }

    pub const fn active_tab(&self) -> RootTab {
        self.active_tab
    }

    pub const fn is_search_open(&self) -> bool {
        self.search_open
    }

    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    pub const fn stack_depth(&self) -> usize {
        self.stack.len()
    }

    pub const fn modal(&self) -> &ActiveModal {
        &self.modal
    }

    pub const fn offline_state(&self) -> &OfflineUpdateState {
        &self.offline_state
    }

    pub fn last_desktop_notification(&self) -> Option<&Notification> {
        self.last_notification.as_ref()
    }

    pub fn has_active_jobs(&self) -> bool {
        !self.jobs.is_empty()
    }

    pub fn is_removing_unused(&self) -> bool {
        self.jobs
            .values()
            .any(|job| job.kind == JobKind::RemoveUnused)
    }

    pub const fn is_system_search_loading(&self) -> bool {
        self.system_search_loading
    }

    pub fn system_search_results(&self) -> &[SystemPackage] {
        &self.system_search_results
    }

    pub fn has_unused_runtimes(&self) -> bool {
        self.runtimes.iter().any(|rt| rt.unused)
    }

    pub fn job_for_target(&self, target_key: &str) -> Option<&ActiveJob> {
        if self.jobs.is_empty() {
            return None;
        }
        self.jobs.values().find(|job| job.target_key == target_key)
    }

    pub fn job_for_origin(&self, origin: &OriginKey) -> Option<&ActiveJob> {
        if self.jobs.is_empty() {
            return None;
        }
        self.job_for_target(&origin.stable_id())
    }

    pub fn update_for_origin(&self, origin: &OriginKey) -> Option<&PendingUpdate> {
        self.updates.iter().find(|update| update.origin == *origin)
    }

    pub fn origin_display_label(&self, app_id: Option<&AppId>, origin: &OriginKey) -> String {
        if let Some(label) = app_id
            .and_then(|id| self.app_by_id(id))
            .and_then(|entry| entry.origin(origin))
            .map(|info| info.display_label.clone())
        {
            return label;
        }
        match origin {
            OriginKey::Flatpak { scope, remote, .. } => tr!(
                "origin-flatpak-label",
                remote = crate::catalog::humanize_remote(remote),
                scope = match scope {
                    FlatpakScope::User => tr!("scope-user"),
                    FlatpakScope::System => tr!("scope-system"),
                }
            ),
            OriginKey::Native { repo, .. } if repo.is_empty() => tr!("origin-native-plain"),
            OriginKey::Native { repo, .. } => tr!(
                "origin-native-repo",
                repo = crate::catalog::humanize_remote(repo)
            ),
        }
    }

    pub fn active_jobs_sorted(&self) -> Vec<&ActiveJob> {
        let mut items: Vec<&ActiveJob> = self.jobs.values().collect();
        items.sort_by_key(|job| job.id);
        items
    }

    pub fn matching_app_indices(&self) -> &[usize] {
        &self.matched_app_indices
    }

    pub(super) fn refresh_matched_apps(&mut self) {
        self.matched_app_indices = launch::compute_matching_apps(
            &self.apps,
            &self.search_index,
            &self.search_query,
            self.search_filter,
        );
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

    pub const fn catalog_rev(&self) -> u64 {
        self.catalog_rev
    }

    pub const fn runtimes_rev(&self) -> u64 {
        self.runtimes_rev
    }

    pub const fn updates_rev(&self) -> u64 {
        self.updates_rev
    }

    pub const fn permissions_rev(&self) -> u64 {
        self.permissions_rev
    }

    pub const fn jobs_rev(&self) -> u64 {
        self.jobs_rev
    }

    pub fn featured_apps(&self) -> Arc<[Arc<AppEntry>]> {
        Arc::clone(&self.featured_apps)
    }

    pub fn categories_with_apps(&self) -> Arc<[(Category, usize)]> {
        Arc::clone(&self.category_counts)
    }

    pub fn more_apps(&self) -> Arc<[Arc<AppEntry>]> {
        Arc::clone(&self.more_apps)
    }

    pub fn installed_apps(&self) -> Arc<[Arc<AppEntry>]> {
        Arc::clone(&self.installed_apps)
    }

    pub fn apps_in_category(
        &self,
        category: Category,
        filter: SourceFilter,
    ) -> Arc<[Arc<AppEntry>]> {
        let Some(pos) = Category::ALL.iter().position(|item| *item == category) else {
            return Arc::from([]);
        };
        if filter == SourceFilter::All {
            return Arc::clone(&self.category_apps[pos]);
        }
        self.category_apps[pos]
            .iter()
            .filter(|entry| entry.matches_filter(filter))
            .cloned()
            .collect::<Vec<_>>()
            .into()
    }

    fn open_app(&mut self, app_id: &AppId) {
        let preferred = SourceKind::from(self.prefs.preferred_source);
        let preferred_scope = FlatpakScope::from(self.prefs.flatpak_scope);
        let (selected_origin, uncached_shots, needs_remote_icon, fetch_perms) = self
            .app_by_id(app_id)
            .map_or((None, Vec::new(), false, None), |entry| {
                let origin = entry.default_origin(preferred, preferred_scope);
                let shots: Vec<usize> = entry
                    .screenshots
                    .iter()
                    .enumerate()
                    .take(2)
                    .filter(|(_, shot)| shot.display_path().is_none() && !shot.load_failed)
                    .map(|(index, _)| index)
                    .collect();
                let perms_target = origin
                    .filter(|info| {
                        info.key.source_kind() == SourceKind::Flatpak && info.permissions.is_none()
                    })
                    .map(|info| (info.key.clone(), info.installed));
                (
                    origin.map(|info| info.key.clone()),
                    shots,
                    matches!(entry.icon, IconSource::RemoteUrl(_)),
                    perms_target,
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
        for index in uncached_shots {
            self.backend.send(BackendCommand::FetchMedia {
                app_id: app_id.clone(),
                screenshot_index: Some(index),
                full_resolution: false,
            });
        }
        if let Some((origin, installed)) = fetch_perms {
            self.backend.send(BackendCommand::FetchPermissions {
                app_id: app_id.clone(),
                origin,
                installed,
            });
        }
    }

    pub(super) fn open_app_uri(&mut self, raw: &str) {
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
        self.refresh_matched_apps();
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

    pub(super) fn change_prefs(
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

    pub(super) fn select_tab(&mut self, tab: RootTab) {
        self.active_tab = tab;
        self.stack.clear();
        self.search_open = false;
        if !self.search_query.is_empty() {
            self.update_search_query(String::new());
        }
    }

    fn handle_navigation(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::SelectTab(index) => {
                self.select_tab(RootTab::from_index(index));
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
                let maybe_fetch = if let Some(PushedPage::AppDetails {
                    app_id,
                    selected_origin,
                    ..
                }) = self.stack.last_mut()
                {
                    *selected_origin = Some(origin.clone());
                    Some(app_id.clone())
                } else {
                    None
                };
                if let Some(app_id) = maybe_fetch
                    && origin.source_kind() == SourceKind::Flatpak
                    && let Some(info) = self
                        .app_by_id(&app_id)
                        .and_then(|entry| entry.origin(&origin))
                    && info.permissions.is_none()
                {
                    self.backend.send(BackendCommand::FetchPermissions {
                        app_id,
                        origin,
                        installed: info.installed,
                    });
                }
                None
            }
            Message::SelectScreenshot(index) => {
                self.select_screenshot(index);
                None
            }
            Message::OpenLightbox(app_id, index) => {
                self.open_lightbox(app_id, index);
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

    fn select_screenshot(&mut self, index: usize) {
        let Some(PushedPage::AppDetails {
            app_id,
            screenshot_index,
            ..
        }) = self.stack.last_mut()
        else {
            return;
        };
        *screenshot_index = index;
        let id = app_id.clone();
        let to_fetch: Vec<usize> = self.app_by_id(&id).map_or_else(Vec::new, |entry| {
            [index, index + 1]
                .into_iter()
                .filter(|&slot| {
                    entry
                        .screenshots
                        .get(slot)
                        .is_some_and(|shot| shot.display_path().is_none() && !shot.load_failed)
                })
                .collect()
        });
        for slot in to_fetch {
            self.backend.send(BackendCommand::FetchMedia {
                app_id: id.clone(),
                screenshot_index: Some(slot),
                full_resolution: false,
            });
        }
    }

    fn open_lightbox(&mut self, app_id: AppId, index: usize) {
        let needs_full = self
            .app_by_id(&app_id)
            .and_then(|entry| entry.screenshots.get(index))
            .is_some_and(|shot| shot.cached_full.is_none() && !shot.load_failed);
        self.modal = ActiveModal::Lightbox {
            app_id: app_id.clone(),
            index,
        };
        if needs_full {
            self.backend.send(BackendCommand::FetchMedia {
                app_id,
                screenshot_index: Some(index),
                full_resolution: true,
            });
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
                let outcome = launch::launch_desktop_entry(desktop_id, token).await;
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
        if next == *index {
            return;
        }
        let id = app_id.clone();
        self.open_lightbox(id, next);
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
                    && job.phase != JobPhase::Canceling
                {
                    job.phase = JobPhase::Canceling;
                    job.allow_cancel = false;
                    self.jobs_rev = self.jobs_rev.wrapping_add(1);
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
                if !self.network_online || self.checking_updates {
                    return None;
                }
                self.checking_updates = true;
                self.updates_rev = self.updates_rev.wrapping_add(1);
                self.backend
                    .send(BackendCommand::RefreshUpdates { force: true });
                None
            }
            Message::UpdateItem(update_id) => {
                self.backend.send(BackendCommand::UpdateItem {
                    update_id,
                    native_offline: self.prefs.native_offline_updates,
                });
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
                self.updates_rev = self.updates_rev.wrapping_add(1);
                self.backend.send(BackendCommand::DismissOfflineResult);
                None
            }
            Message::RemoveUnusedRuntimes => {
                if !self.is_removing_unused() {
                    self.backend.send(BackendCommand::RemoveUnusedRuntimes);
                }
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
            Message::NotificationAction(action) => self.handle_notification_action(action),
            Message::SetSearchFilter(filter) => {
                self.search_filter = filter;
                self.refresh_matched_apps();
            }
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
        let mut subs = vec![
            self.backend_events_subscription(),
            self.settings
                .followed::<AgoraPreferences>()
                .map(Message::PrefsChanged),
        ];
        if let Some(notifier) = &self.notifier {
            subs.push(notifier.actions().map(Message::NotificationAction));
        }
        subs
    }
}

pub fn default_settings() -> Settings {
    Settings::of(APP_ID)
}
