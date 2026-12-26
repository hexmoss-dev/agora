use crate::{
    backend::BackendCommand,
    catalog::media::validate_external_link,
    model::{AppId, FlatpakScope, JobPhase, SourceFilter, SourceKind},
    tr,
};

use super::{ActiveModal, Agora, Message, PushedPage, RootTab, launch};

impl Agora {
    pub(super) fn handle_navigation(&mut self, message: Message) -> Option<Message> {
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
                    if self.prefs.show_system_packages && self.native_availability.is_available() {
                        self.backend.send(BackendCommand::SearchSystemPackages {
                            query: self.search_query.clone(),
                            generation,
                        });
                    } else {
                        self.system_search_loading = false;
                    }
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

    pub(super) fn handle_details(&mut self, message: Message) -> Option<Message> {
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

    pub(super) fn handle_jobs(&mut self, message: Message) -> Option<Message> {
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

    pub(super) fn handle_sources(&mut self, message: Message) -> Option<Message> {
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

    pub(super) fn handle_prefs_and_misc(&mut self, message: Message) {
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
