use std::{collections::HashMap, path::PathBuf, sync::Arc};

use meridian_toolkit::{
    notifications::{Notification, NotificationAction, Priority},
    prelude::*,
};

use crate::{
    backend::{BackendCommand, BackendEvent, CatalogSnapshot},
    model::{
        APP_ID, ActiveJob, AppEntry, AppId, BackendError, FlatpakScope, IconSource, JobKind,
        JobPhase, OfflineUpdateState, OriginKey, PermissionItem,
    },
    tr,
};

use super::{
    ActiveModal, Agora, Message, PushedPage, RootTab,
    launch::{
        build_search_index, compute_category_apps, compute_category_counts, compute_featured_apps,
        compute_installed_apps, compute_more_app_indices,
    },
};

impl Agora {
    pub(super) fn backend_events_subscription(&self) -> Subscription<Message> {
        let key = BackendEventsKey {
            id: self.backend_sub_id,
            rx: self.backend.events(),
        };
        Subscription::new(key, listen_backend_events)
    }

    pub(super) fn handle_notification_action(&mut self, action: NotificationAction) {
        if let Some(token) = action.activation_token {
            self.sender.activate(token);
        } else {
            self.sender.raise();
        }
        if action.action == "show-updates" {
            self.select_tab(RootTab::Updates);
        }
    }

    fn send_desktop_notification(&mut self, note: Notification) {
        self.last_notification = Some(note.clone());
        let Some(notifier) = self.notifier.clone() else {
            return;
        };
        meridian_loop::spawn(async move {
            if let Err(error) = notifier.send(&note).await {
                tracing::warn!("could not send desktop notification: {error}");
            }
        });
    }

    fn reconcile_offline_notification(&mut self, initial_load: bool) {
        if initial_load {
            self.offline_prepared_notified =
                matches!(self.offline_state, OfflineUpdateState::Prepared { .. });
            return;
        }
        match self.offline_state {
            OfflineUpdateState::Prepared { count } if count > 0 => {
                if !self.offline_prepared_notified {
                    self.offline_prepared_notified = true;
                    let body = tr!("banner-offline-ready", count = count as u64);
                    self.send_desktop_notification(offline_ready_notification(body));
                }
            }
            _ => self.offline_prepared_notified = false,
        }
    }

    pub(super) fn apply_snapshot(&mut self, mut snapshot: CatalogSnapshot) {
        let was_loading = self.loading;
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
        self.runtimes = Arc::from(snapshot.runtimes);
        self.updates = Arc::from(snapshot.updates);
        self.repos = snapshot.repos;
        self.native_availability = snapshot.native_availability;
        if !self.native_availability.is_available() {
            self.clear_system_search();
        }
        self.flatpak_availability = snapshot.flatpak_availability;
        self.notify_backend_availability_once();
        self.offline_state = snapshot.offline_state;
        self.reconcile_offline_notification(was_loading);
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
                self.updates = Arc::from(updates);
                self.offline_state = offline_state;
                self.reconcile_offline_notification(false);
                self.last_checked_epoch = Some(last_checked_epoch);
                self.updates_rev = self.updates_rev.wrapping_add(1);
            }
            BackendEvent::RuntimesUpdated(runtimes) => {
                self.runtimes = Arc::from(runtimes);
                self.runtimes_rev = self.runtimes_rev.wrapping_add(1);
            }
            BackendEvent::SystemSearchResults {
                generation,
                packages,
            } => {
                if generation == self.search_generation {
                    self.system_search_loading = false;
                    self.system_search_results = packages.into();
                    self.bump_search_rev();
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
            BackendEvent::JobUpdated(job) => self.handle_job_updated(job),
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

    fn handle_job_updated(&mut self, job: ActiveJob) {
        if self
            .jobs
            .get(&job.id)
            .is_some_and(|existing| existing.phase == JobPhase::Canceling)
        {
            return;
        }
        self.jobs.insert(job.id, job);
        self.refresh_active_jobs_cache();
    }

    fn handle_job_finished(&mut self, job_id: u64, outcome: Result<String, BackendError>) {
        let finished_job = self.jobs.remove(&job_id);
        self.refresh_active_jobs_cache();
        match outcome {
            Ok(text) => {
                self.sender.toast(text.clone());
                if let Some(job) = finished_job
                    && let Some(note) = job_finished_notification(&job, &text)
                {
                    if job.kind == JobKind::PrepareOffline {
                        self.offline_prepared_notified = true;
                    }
                    self.send_desktop_notification(note);
                }
            }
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
                let updated = Arc::clone(app_arc);
                self.replace_app_in_cached_views(&updated);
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

    fn replace_app_in_cached_views(&mut self, updated: &Arc<AppEntry>) {
        replace_in_arc_slice(&mut self.featured_apps, updated);
        replace_in_arc_slice(&mut self.more_apps, updated);
        if updated.is_installed() {
            replace_in_arc_slice(&mut self.installed_apps, updated);
        }
        for category in &updated.categories {
            if let Some(pos) = crate::model::Category::ALL
                .iter()
                .position(|item| item == category)
            {
                let slices = &mut self.category_apps[pos];
                replace_in_arc_slice(&mut slices.all, updated);
                replace_in_arc_slice(&mut slices.flatpak, updated);
                replace_in_arc_slice(&mut slices.native, updated);
            }
        }
        if replace_in_arc_slice(&mut self.matched_apps, updated) {
            self.bump_search_rev();
        }
        self.catalog_rev = self.catalog_rev.wrapping_add(1);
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

fn job_finished_notification(job: &ActiveJob, summary: &str) -> Option<Notification> {
    let note = match job.kind {
        JobKind::Install | JobKind::InstallLocal => Notification::new(
            format!("job-install-{}", job.target_key),
            tr!("notification-install-complete-title"),
        )
        .body(summary)
        .icon(APP_ID)
        .priority(Priority::Normal),
        JobKind::Remove => Notification::new(
            format!("job-remove-{}", job.target_key),
            tr!("notification-remove-complete-title"),
        )
        .body(summary)
        .icon(APP_ID)
        .priority(Priority::Normal),
        JobKind::Update | JobKind::UpdateAll => Notification::new(
            "updates-complete",
            tr!("notification-update-complete-title"),
        )
        .body(summary)
        .icon(APP_ID)
        .priority(Priority::Normal)
        .default_action("show-updates"),
        JobKind::PrepareOffline => offline_ready_notification(summary.to_owned()),
        JobKind::RemoveUnused => return None,
    };
    Some(note)
}

fn offline_ready_notification(body: String) -> Notification {
    Notification::new(
        "offline-updates-ready",
        tr!("notification-offline-ready-title"),
    )
    .body(body)
    .icon(APP_ID)
    .priority(Priority::Normal)
    .default_action("show-updates")
    .button(tr!("action-open-updates"), "show-updates")
}

fn replace_in_arc_slice(slice: &mut Arc<[Arc<AppEntry>]>, updated: &Arc<AppEntry>) -> bool {
    let Some(pos) = slice.iter().position(|entry| entry.id == updated.id) else {
        return false;
    };
    let mut next: Vec<Arc<AppEntry>> = slice.iter().cloned().collect();
    next[pos] = Arc::clone(updated);
    *slice = next.into();
    true
}
