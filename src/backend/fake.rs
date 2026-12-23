mod catalog;

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Arc,
};

use crate::{
    backend::{BackendCommand, BackendEvent, BackendHandle, CatalogSnapshot},
    model::{
        ActiveJob, AppEntry, AppId, AppLinks, BackendAvailability, BackendError, Category,
        FlatpakScope, IconSource, JobKind, JobPhase, LocalFileKind, LocalPackageInfo,
        OfflineUpdateState, OriginInfo, OriginKey, PendingUpdate, PermissionItem, PermissionLevel,
        ReleaseNote, RemovalImpact, RepoKind, RepoSource, RuntimeEntry, Screenshot, SourceKind,
        SystemPackage, UpdateSeverity,
    },
};

#[derive(Debug, Clone)]
pub struct FakeConfig {
    pub native_availability: BackendAvailability,
    pub flatpak_availability: BackendAvailability,
    pub offline_state: OfflineUpdateState,
    pub network_online: bool,
    pub fail_next_operation: Option<BackendError>,
    pub simulate_dependents: Vec<String>,
    pub hold_jobs_for_cancel_test: bool,
    pub allow_cancel_held_jobs: bool,
}

impl Default for FakeConfig {
    fn default() -> Self {
        Self {
            native_availability: BackendAvailability::Available,
            flatpak_availability: BackendAvailability::Available,
            offline_state: OfflineUpdateState::None,
            network_online: true,
            fail_next_operation: None,
            simulate_dependents: Vec::new(),
            hold_jobs_for_cancel_test: false,
            allow_cancel_held_jobs: true,
        }
    }
}

pub fn spawn_fake_backend(config: FakeConfig) -> BackendHandle {
    let (cmd_tx, cmd_rx) = async_channel::unbounded();
    let (evt_tx, evt_rx) = async_channel::unbounded();
    let mut state = FakeState::seeded(config);

    meridian_loop::spawn(async move {
        while let Ok(command) = cmd_rx.recv().await {
            state.handle(command, &evt_tx).await;
        }
    });

    BackendHandle::new(cmd_tx, evt_rx)
}

struct FakeState {
    config: FakeConfig,
    apps: Vec<AppEntry>,
    system_packages: Vec<SystemPackage>,
    runtimes: Vec<RuntimeEntry>,
    updates: Vec<PendingUpdate>,
    repos: Vec<RepoSource>,
    next_job_id: u64,
    held_jobs: HashMap<u64, ActiveJob>,
    canceled_jobs: HashSet<u64>,
    last_checked_epoch: Option<i64>,
}

impl FakeState {
    fn seeded(config: FakeConfig) -> Self {
        let native_available = config.native_availability.is_available();
        let flatpak_available = config.flatpak_availability.is_available();
        let apps = sample_apps(native_available, flatpak_available);
        let updates = sample_updates(native_available, flatpak_available);
        let repos = sample_repos(native_available, flatpak_available);
        let runtimes = if flatpak_available {
            sample_runtimes()
        } else {
            Vec::new()
        };
        Self {
            config,
            apps,
            system_packages: sample_system_packages(),
            runtimes,
            updates,
            repos,
            next_job_id: 1,
            held_jobs: HashMap::new(),
            canceled_jobs: HashSet::new(),
            last_checked_epoch: Some(1_765_900_000),
        }
    }

    fn snapshot(&self) -> CatalogSnapshot {
        CatalogSnapshot {
            apps: self.apps.iter().cloned().map(Arc::new).collect(),
            runtimes: self.runtimes.clone(),
            updates: self.updates.clone(),
            repos: self.repos.clone(),
            native_availability: self.config.native_availability.clone(),
            flatpak_availability: self.config.flatpak_availability.clone(),
            offline_state: self.config.offline_state.clone(),
            network_online: self.config.network_online,
            last_checked_epoch: self.last_checked_epoch,
        }
    }

    async fn handle(&mut self, command: BackendCommand, tx: &async_channel::Sender<BackendEvent>) {
        match command {
            BackendCommand::LoadInitial => self.send_snapshot(tx).await,
            BackendCommand::RefreshUpdates { .. } => self.refresh_updates(tx).await,
            BackendCommand::SearchSystemPackages { query, generation } => {
                let packages = self.search_system_packages(&query);
                let _ = tx
                    .send(BackendEvent::SystemSearchResults {
                        generation,
                        packages,
                    })
                    .await;
            }
            BackendCommand::InstallOrigin {
                app_id,
                app_name,
                origin,
            } => self.run_install(app_id, app_name, origin, tx).await,
            BackendCommand::SimulateRemove {
                app_id,
                app_name,
                origin,
            } => self.simulate_remove(app_id, app_name, origin, tx).await,
            BackendCommand::RemoveOrigin {
                app_id,
                app_name,
                origin,
                ..
            } => self.run_remove(app_id, app_name, origin, tx).await,
            BackendCommand::UpdateItem { update_id, .. } => {
                self.run_single_update(&update_id, tx).await;
            }
            BackendCommand::UpdateAll { native_offline } => {
                self.run_update_all(native_offline, tx).await;
            }
            BackendCommand::UpdateSystemGroup { native_offline } => {
                self.run_system_updates(native_offline, tx).await;
            }
            BackendCommand::TriggerOfflineReboot => {
                self.config.offline_state = OfflineUpdateState::CompletedSuccess;
                let _ = tx.send(BackendEvent::OfflineRebootResult(Ok(()))).await;
                self.send_snapshot(tx).await;
            }
            BackendCommand::DismissOfflineResult => {
                self.config.offline_state = OfflineUpdateState::None;
                self.send_snapshot(tx).await;
            }
            BackendCommand::CancelJob { job_id } => self.cancel_job(job_id, tx).await,
            BackendCommand::RemoveUnusedRuntimes => {
                self.runtimes.retain(|runtime| !runtime.unused);
                self.send_snapshot(tx).await;
            }
            BackendCommand::ToggleRepo { id, kind, enabled } => {
                self.toggle_repo(&id, kind, enabled, tx).await;
            }
            BackendCommand::AddFlatpakRemote { name, url, scope } => {
                self.add_flatpak_remote(name, url, scope, tx).await;
            }
            BackendCommand::RemoveFlatpakRemote { name, scope } => {
                self.repos
                    .retain(|repo| !(repo.id == name && repo.kind == RepoKind::Flatpak(scope)));
                let _ = tx
                    .send(BackendEvent::ReposUpdated(self.repos.clone()))
                    .await;
            }
            BackendCommand::InspectLocalFile { path } => {
                let _ = tx
                    .send(BackendEvent::LocalFileInspected(inspect_fake_local_file(
                        &path,
                    )))
                    .await;
            }
            BackendCommand::InstallLocalFile { info, .. } => self.run_install_local(info, tx).await,
            BackendCommand::FetchMedia {
                app_id,
                screenshot_index,
                full_resolution,
            } => {
                self.fetch_fake_media(app_id, screenshot_index, full_resolution, tx)
                    .await;
            }
            BackendCommand::FetchPermissions { app_id, origin, .. } => {
                let permissions = self
                    .apps
                    .iter()
                    .find(|entry| entry.id == app_id)
                    .and_then(|entry| entry.origin(&origin))
                    .and_then(|info| info.permissions.clone());
                let _ = tx
                    .send(BackendEvent::PermissionsLoaded {
                        app_id,
                        origin,
                        permissions,
                    })
                    .await;
            }
            BackendCommand::SyncUpdateTimer { .. }
            | BackendCommand::ReconcileUpdateTimer { .. } => {}
        }
    }

    async fn fetch_fake_media(
        &self,
        app_id: AppId,
        screenshot_index: Option<usize>,
        full_resolution: bool,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
        let cached = self
            .apps
            .iter()
            .find(|entry| entry.id == app_id)
            .and_then(|entry| screenshot_index.and_then(|idx| entry.screenshots.get(idx)))
            .and_then(|shot| {
                shot.cached_full
                    .clone()
                    .or_else(|| shot.cached_thumbnail.clone())
            });
        let event = match cached {
            Some(path) => BackendEvent::MediaCached {
                app_id,
                screenshot_index,
                full_resolution,
                path,
            },
            None => BackendEvent::MediaFailed {
                app_id,
                screenshot_index,
                full_resolution,
            },
        };
        let _ = tx.send(event).await;
    }

    async fn send_snapshot(&self, tx: &async_channel::Sender<BackendEvent>) {
        let _ = tx
            .send(BackendEvent::CatalogLoaded(Box::new(self.snapshot())))
            .await;
    }

    async fn refresh_updates(&mut self, tx: &async_channel::Sender<BackendEvent>) {
        self.last_checked_epoch = Some(1_765_950_000);
        let _ = tx
            .send(BackendEvent::UpdatesRefreshed {
                updates: self.updates.clone(),
                offline_state: self.config.offline_state.clone(),
                last_checked_epoch: 1_765_950_000,
            })
            .await;
    }

    async fn simulate_remove(
        &self,
        app_id: Option<AppId>,
        app_name: String,
        origin: OriginKey,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
        let dependents = if origin.source_kind() == SourceKind::Native {
            self.config.simulate_dependents.clone()
        } else {
            Vec::new()
        };
        let _ = tx
            .send(BackendEvent::RemovalSimulated(Ok(RemovalImpact {
                origin,
                app_id,
                app_name,
                dependent_packages: dependents,
            })))
            .await;
    }

    fn search_system_packages(&self, query: &str) -> Vec<SystemPackage> {
        if !self.config.native_availability.is_available() {
            return Vec::new();
        }
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        self.system_packages
            .iter()
            .filter(|pkg| {
                pkg.name.to_lowercase().contains(&needle)
                    || pkg.summary.to_lowercase().contains(&needle)
            })
            .cloned()
            .collect()
    }

    async fn run_install(
        &mut self,
        app_id: Option<AppId>,
        app_name: String,
        origin: OriginKey,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
        let job_id = self.alloc_job_id();
        let job = ActiveJob {
            id: job_id,
            target_key: origin.stable_id(),
            title: app_name.clone(),
            kind: JobKind::Install,
            phase: JobPhase::Downloading,
            progress: Some(0.45),
            status_text: format!("Downloading {app_name}"),
            allow_cancel: self.config.allow_cancel_held_jobs,
        };
        let _ = tx.send(BackendEvent::JobUpdated(job.clone())).await;

        if self.config.hold_jobs_for_cancel_test {
            self.held_jobs.insert(job_id, job);
            return;
        }
        if let Some(error) = self.config.fail_next_operation.take() {
            let _ = tx
                .send(BackendEvent::JobFinished {
                    job_id,
                    outcome: Err(error),
                })
                .await;
            return;
        }
        self.set_origin_installed(app_id.as_ref(), &origin, true);
        let _ = tx
            .send(BackendEvent::JobFinished {
                job_id,
                outcome: Ok(format!("{app_name} installed")),
            })
            .await;
        let _ = tx
            .send(BackendEvent::CatalogLoaded(Box::new(self.snapshot())))
            .await;
    }

    async fn run_remove(
        &mut self,
        app_id: Option<AppId>,
        app_name: String,
        origin: OriginKey,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
        let job_id = self.alloc_job_id();
        let job = ActiveJob {
            id: job_id,
            target_key: origin.stable_id(),
            title: app_name.clone(),
            kind: JobKind::Remove,
            phase: JobPhase::Applying,
            progress: Some(0.5),
            status_text: format!("Removing {app_name}"),
            allow_cancel: false,
        };
        let _ = tx.send(BackendEvent::JobUpdated(job)).await;
        self.set_origin_installed(app_id.as_ref(), &origin, false);
        self.updates.retain(|update| update.origin != origin);
        let _ = tx
            .send(BackendEvent::JobFinished {
                job_id,
                outcome: Ok(format!("{app_name} uninstalled")),
            })
            .await;
        let _ = tx
            .send(BackendEvent::CatalogLoaded(Box::new(self.snapshot())))
            .await;
    }

    async fn run_single_update(
        &mut self,
        update_id: &str,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
        let Some(pos) = self.updates.iter().position(|item| item.id == update_id) else {
            return;
        };
        let update = self.updates.remove(pos);
        let job_id = self.alloc_job_id();
        let _ = tx
            .send(BackendEvent::JobUpdated(ActiveJob {
                id: job_id,
                target_key: update.origin.stable_id(),
                title: update.name.clone(),
                kind: JobKind::Update,
                phase: JobPhase::Applying,
                progress: Some(0.8),
                status_text: format!("Updating {}", update.name),
                allow_cancel: true,
            }))
            .await;
        self.apply_update_version(&update);
        let _ = tx
            .send(BackendEvent::JobFinished {
                job_id,
                outcome: Ok(format!("{} updated", update.name)),
            })
            .await;
        let _ = tx
            .send(BackendEvent::CatalogLoaded(Box::new(self.snapshot())))
            .await;
    }

    async fn run_update_all(
        &mut self,
        native_offline: bool,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
        let job_id = self.alloc_job_id();
        let mut native_count = 0_usize;
        let pending = std::mem::take(&mut self.updates);
        let mut remaining = Vec::new();
        for update in pending {
            if native_offline && update.origin.source_kind() == SourceKind::Native {
                native_count += 1;
                remaining.push(update);
            } else {
                self.apply_update_version(&update);
            }
        }
        self.updates = remaining;
        if native_count > 0 {
            self.config.offline_state = OfflineUpdateState::Prepared {
                count: native_count,
            };
        }
        let (kind, target_key, title, message) = if native_count > 0 {
            (
                JobKind::PrepareOffline,
                "system-updates",
                "System Updates",
                "System updates ready to install on restart".to_owned(),
            )
        } else {
            (
                JobKind::UpdateAll,
                "flatpak-updates-user",
                "Update All",
                "All software updated".to_owned(),
            )
        };
        let _ = tx
            .send(BackendEvent::JobUpdated(ActiveJob {
                id: job_id,
                target_key: target_key.to_owned(),
                title: title.to_owned(),
                kind,
                phase: JobPhase::Applying,
                progress: Some(0.9),
                status_text: title.to_owned(),
                allow_cancel: false,
            }))
            .await;
        let _ = tx
            .send(BackendEvent::JobFinished {
                job_id,
                outcome: Ok(message),
            })
            .await;
        let _ = tx
            .send(BackendEvent::CatalogLoaded(Box::new(self.snapshot())))
            .await;
    }

    async fn run_system_updates(
        &mut self,
        native_offline: bool,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
        let job_id = self.alloc_job_id();
        let system_updates: Vec<PendingUpdate> = self
            .updates
            .iter()
            .filter(|update| !update.is_app_update())
            .cloned()
            .collect();
        let native_count = system_updates
            .iter()
            .filter(|update| update.origin.source_kind() == SourceKind::Native)
            .count();
        if native_offline && native_count > 0 {
            self.config.offline_state = OfflineUpdateState::Prepared {
                count: native_count,
            };
            self.updates.retain(|update| {
                update.origin.source_kind() == SourceKind::Native || update.is_app_update()
            });
        } else {
            self.updates.retain(PendingUpdate::is_app_update);
        }
        let (kind, summary) = if native_offline && native_count > 0 {
            (
                JobKind::PrepareOffline,
                "System updates ready to install on restart".to_owned(),
            )
        } else {
            (JobKind::UpdateAll, "System updates installed".to_owned())
        };
        let _ = tx
            .send(BackendEvent::JobUpdated(ActiveJob {
                id: job_id,
                target_key: "system-updates".to_owned(),
                title: "System Updates".to_owned(),
                kind,
                phase: JobPhase::Applying,
                progress: Some(0.9),
                status_text: "System Updates".to_owned(),
                allow_cancel: false,
            }))
            .await;
        let _ = tx
            .send(BackendEvent::JobFinished {
                job_id,
                outcome: Ok(summary),
            })
            .await;
        let _ = tx
            .send(BackendEvent::CatalogLoaded(Box::new(self.snapshot())))
            .await;
    }

    async fn cancel_job(&mut self, job_id: u64, tx: &async_channel::Sender<BackendEvent>) {
        if let Some(job) = self.held_jobs.remove(&job_id) {
            if !job.allow_cancel {
                self.held_jobs.insert(job_id, job);
                return;
            }
            self.canceled_jobs.insert(job_id);
            let _ = tx
                .send(BackendEvent::JobFinished {
                    job_id,
                    outcome: Err(BackendError::Canceled),
                })
                .await;
        }
    }

    async fn toggle_repo(
        &mut self,
        id: &str,
        kind: RepoKind,
        enabled: bool,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
        if let Some(repo) = self
            .repos
            .iter_mut()
            .find(|repo| repo.id == id && repo.kind == kind)
        {
            repo.enabled = enabled;
        }
        let _ = tx
            .send(BackendEvent::ReposUpdated(self.repos.clone()))
            .await;
    }

    async fn add_flatpak_remote(
        &mut self,
        name: String,
        url: String,
        scope: FlatpakScope,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
        let trimmed_name = name.trim();
        let trimmed_url = url.trim();
        if trimmed_name.is_empty() || !trimmed_url.starts_with("https://") {
            let _ = tx
                .send(BackendEvent::NoticeError(BackendError::InvalidInput(
                    "Remote name and https:// URL are required".to_owned(),
                )))
                .await;
            return;
        }
        self.repos.push(RepoSource {
            id: trimmed_name.to_owned(),
            title: trimmed_name.to_owned(),
            url: Some(trimmed_url.to_owned()),
            description: Some(trimmed_url.to_owned()),
            enabled: true,
            kind: RepoKind::Flatpak(scope),
        });
        let _ = tx
            .send(BackendEvent::ReposUpdated(self.repos.clone()))
            .await;
    }

    async fn run_install_local(
        &mut self,
        info: LocalPackageInfo,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
        let job_id = self.alloc_job_id();
        let _ = tx
            .send(BackendEvent::JobUpdated(ActiveJob {
                id: job_id,
                target_key: format!("local:{}", info.path.display()),
                title: info.name.clone(),
                kind: JobKind::InstallLocal,
                phase: JobPhase::Applying,
                progress: Some(0.9),
                status_text: format!("Installing {}", info.name),
                allow_cancel: false,
            }))
            .await;
        let _ = tx
            .send(BackendEvent::JobFinished {
                job_id,
                outcome: Ok(format!("{} installed", info.name)),
            })
            .await;
    }

    fn set_origin_installed(
        &mut self,
        app_id: Option<&AppId>,
        origin: &OriginKey,
        installed: bool,
    ) {
        if let Some(app) = app_id.and_then(|id| self.apps.iter_mut().find(|entry| entry.id == *id))
            && let Some(item) = app.origins.iter_mut().find(|item| item.key == *origin)
        {
            item.installed = installed;
            if installed {
                item.installed_version = item.available_version.clone();
            } else {
                item.installed_version = None;
            }
            return;
        }
        if let OriginKey::Native { package_name, .. } = origin
            && let Some(pkg) = self
                .system_packages
                .iter_mut()
                .find(|pkg| pkg.name == *package_name)
        {
            pkg.installed = installed;
        }
    }

    fn apply_update_version(&mut self, update: &PendingUpdate) {
        if let Some(app_id) = &update.app_id
            && let Some(app) = self.apps.iter_mut().find(|entry| entry.id == *app_id)
            && let Some(origin) = app
                .origins
                .iter_mut()
                .find(|item| item.key == update.origin)
        {
            origin.installed_version = Some(update.new_version.clone());
            origin.available_version = Some(update.new_version.clone());
        }
    }

    fn alloc_job_id(&mut self) -> u64 {
        let id = self.next_job_id;
        self.next_job_id += 1;
        id
    }
}

fn inspect_fake_local_file(path: &Path) -> Result<LocalPackageInfo, BackendError> {
    if path.is_file() {
        return crate::backend::local::inspect_local_file(path);
    }
    let name = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .ok_or_else(|| BackendError::InvalidInput("Missing file name".to_owned()))?
        .to_owned();
    let kind = match path.extension().and_then(|ext| ext.to_str()) {
        Some("flatpakref") => LocalFileKind::FlatpakRef,
        Some("flatpakrepo") => LocalFileKind::FlatpakRepo,
        Some("flatpak") => LocalFileKind::FlatpakBundle,
        Some("rpm") => LocalFileKind::Rpm,
        Some("deb") => LocalFileKind::Deb,
        _ => {
            return Err(BackendError::InvalidInput(format!(
                "Unsupported package file: {}",
                path.display()
            )));
        }
    };
    Ok(LocalPackageInfo {
        path: path.to_path_buf(),
        kind,
        name: name.clone(),
        id: Some(format!("org.example.{name}")),
        version: Some("1.0.0".to_owned()),
        summary: Some("Local software package ready to install".to_owned()),
        remote_url: matches!(kind, LocalFileKind::FlatpakRef | LocalFileKind::FlatpakRepo)
            .then(|| "https://dl.flathub.org/repo/".to_owned()),
        signed: matches!(kind, LocalFileKind::FlatpakRef | LocalFileKind::FlatpakRepo),
        size_bytes: 4_200_000,
    })
}

fn sample_apps(native_available: bool, flatpak_available: bool) -> Vec<AppEntry> {
    let mut apps = Vec::new();
    if let Some(blender) = sample_blender(native_available, flatpak_available) {
        apps.push(blender);
    }
    if let Some(firefox) = sample_firefox(native_available, flatpak_available) {
        apps.push(firefox);
    }
    if flatpak_available {
        apps.push(sample_vlc());
    }
    if native_available {
        apps.push(sample_caret());
    }
    catalog::append_extra_demo_apps(&mut apps, native_available, flatpak_available);
    apps.sort_by_key(|entry| entry.name.to_lowercase());
    apps
}

fn sample_blender(native_available: bool, flatpak_available: bool) -> Option<AppEntry> {
    let mut origins = Vec::new();
    if flatpak_available {
        origins.push(OriginInfo {
            key: OriginKey::Flatpak {
                scope: FlatpakScope::User,
                remote: "flathub".to_owned(),
                ref_name: "app/org.blender.Blender/x86_64/stable".to_owned(),
            },
            display_label: "Flatpak (Flathub · User)".to_owned(),
            installed: false,
            installed_version: None,
            available_version: Some("4.3.2".to_owned()),
            download_size: Some(295_000_000),
            installed_size: Some(890_000_000),
            branch: Some("stable".to_owned()),
            eol_message: None,
            verified: true,
            verified_website: Some("blender.org".to_owned()),
            permissions: Some(vec![
                PermissionItem {
                    icon: "folder-symbolic".to_owned(),
                    title: "Home Folder Access".to_owned(),
                    subtitle: "Can read and write files in your home folder".to_owned(),
                    level: PermissionLevel::Moderate,
                },
                PermissionItem {
                    icon: "security-high-symbolic".to_owned(),
                    title: "No Network Access".to_owned(),
                    subtitle: "Runs isolated from the network".to_owned(),
                    level: PermissionLevel::Safe,
                },
            ]),
        });
    }
    if native_available {
        origins.push(OriginInfo {
            key: OriginKey::Native {
                package_name: "blender".to_owned(),
                repo: "fedora".to_owned(),
            },
            display_label: "System Package (Fedora)".to_owned(),
            installed: false,
            installed_version: None,
            available_version: Some("4.3.1".to_owned()),
            download_size: Some(140_000_000),
            installed_size: Some(520_000_000),
            branch: None,
            eol_message: None,
            verified: false,
            verified_website: None,
            permissions: Some(Vec::new()),
        });
    }
    if origins.is_empty() {
        return None;
    }
    Some(AppEntry {
        id: AppId("org.blender.Blender".to_owned()),
        name: "Blender".to_owned(),
        summary: "Free and open source 3D creation suite".to_owned(),
        description_markup: "<p>Blender supports the entirety of the 3D pipeline: modeling, rigging, animation, simulation, rendering, compositing and motion tracking.</p><ul><li>Cycles path-tracer with GPU acceleration</li><li>Sculpting and Grease Pencil 2D drawing</li></ul>".to_owned(),
        developer: Some("Blender Foundation".to_owned()),
        license: Some("GPL-3.0-or-later".to_owned()),
        age_rating: Some("All Ages".to_owned()),
        categories: vec![Category::Graphics, Category::Create],
        icon: IconSource::Themed("blender".to_owned()),
        screenshots: vec![Screenshot {
            caption: Some("3D viewport workspace".to_owned()),
            thumbnail_url: None,
            full_url: "https://example.invalid/blender-1.png".to_owned(),
            cached_thumbnail: None,
            cached_full: None,
            is_default: true,
            load_failed: false,
        }],
        releases: vec![ReleaseNote {
            version: "4.3.2".to_owned(),
            date: Some("2026-11-18".to_owned()),
            description_markup: Some("<p>Stability fixes for Vulkan viewport rendering.</p>".to_owned()),
        }],
        links: AppLinks {
            homepage: Some("https://www.blender.org".to_owned()),
            bugtracker: Some("https://projects.blender.org".to_owned()),
            donation: Some("https://fund.blender.org".to_owned()),
            vcs_browser: None,
        },
        launchable_desktop_id: Some("org.blender.Blender.desktop".to_owned()),
        origins,
        featured: true,
    })
}

fn sample_firefox(native_available: bool, flatpak_available: bool) -> Option<AppEntry> {
    let mut origins = Vec::new();
    if flatpak_available {
        origins.push(OriginInfo {
            key: OriginKey::Flatpak {
                scope: FlatpakScope::System,
                remote: "flathub".to_owned(),
                ref_name: "app/org.mozilla.firefox/x86_64/stable".to_owned(),
            },
            display_label: "Flatpak (Flathub · System)".to_owned(),
            installed: true,
            installed_version: Some("134.0".to_owned()),
            available_version: Some("135.0".to_owned()),
            download_size: Some(92_000_000),
            installed_size: Some(285_000_000),
            branch: Some("stable".to_owned()),
            eol_message: None,
            verified: true,
            verified_website: Some("mozilla.org".to_owned()),
            permissions: Some(vec![
                PermissionItem {
                    icon: "network-wired-symbolic".to_owned(),
                    title: "Network Access".to_owned(),
                    subtitle: "Can connect to the internet".to_owned(),
                    level: PermissionLevel::Moderate,
                },
                PermissionItem {
                    icon: "folder-download-symbolic".to_owned(),
                    title: "Downloads Folder".to_owned(),
                    subtitle: "Can read and write files in Downloads".to_owned(),
                    level: PermissionLevel::Safe,
                },
            ]),
        });
    }
    if native_available {
        origins.push(OriginInfo {
            key: OriginKey::Native {
                package_name: "firefox".to_owned(),
                repo: "fedora".to_owned(),
            },
            display_label: "System Package (Fedora)".to_owned(),
            installed: !flatpak_available,
            installed_version: (!flatpak_available).then(|| "134.0".to_owned()),
            available_version: Some("135.0".to_owned()),
            download_size: Some(105_000_000),
            installed_size: Some(290_000_000),
            branch: None,
            eol_message: None,
            verified: false,
            verified_website: None,
            permissions: Some(Vec::new()),
        });
    }
    if origins.is_empty() {
        return None;
    }
    Some(AppEntry {
        id: AppId("org.mozilla.firefox".to_owned()),
        name: "Firefox".to_owned(),
        summary: "Fast, private and safe web browser".to_owned(),
        description_markup: "<p>Browse the web with strong privacy protections and hardware-accelerated Wayland rendering.</p>".to_owned(),
        developer: Some("Mozilla".to_owned()),
        license: Some("MPL-2.0".to_owned()),
        age_rating: Some("All Ages".to_owned()),
        categories: vec![Category::Network],
        icon: IconSource::Themed("firefox".to_owned()),
        screenshots: Vec::new(),
        releases: vec![ReleaseNote {
            version: "135.0".to_owned(),
            date: Some("2026-12-01".to_owned()),
            description_markup: Some("<p>Security updates and improved HDR playback.</p>".to_owned()),
        }],
        links: AppLinks {
            homepage: Some("https://www.mozilla.org/firefox".to_owned()),
            bugtracker: None,
            donation: None,
            vcs_browser: None,
        },
        launchable_desktop_id: Some("org.mozilla.firefox.desktop".to_owned()),
        origins,
        featured: true,
    })
}

fn sample_vlc() -> AppEntry {
    AppEntry {
        id: AppId("org.videolan.VLC".to_owned()),
        name: "VLC".to_owned(),
        summary: "Multimedia player for audio and video streams".to_owned(),
        description_markup:
            "<p>Play local media files, discs, and network streams with hardware decoding.</p>"
                .to_owned(),
        developer: Some("VideoLAN".to_owned()),
        license: Some("GPL-2.0-or-later".to_owned()),
        age_rating: Some("All Ages".to_owned()),
        categories: vec![Category::AudioVideo],
        icon: IconSource::Themed("vlc".to_owned()),
        screenshots: Vec::new(),
        releases: Vec::new(),
        links: AppLinks::default(),
        launchable_desktop_id: Some("org.videolan.VLC.desktop".to_owned()),
        origins: vec![OriginInfo {
            key: OriginKey::Flatpak {
                scope: FlatpakScope::User,
                remote: "flathub".to_owned(),
                ref_name: "app/org.videolan.VLC/x86_64/stable".to_owned(),
            },
            display_label: "Flatpak (Flathub · User)".to_owned(),
            installed: true,
            installed_version: Some("3.0.21".to_owned()),
            available_version: Some("3.0.21".to_owned()),
            download_size: Some(48_000_000),
            installed_size: Some(150_000_000),
            branch: Some("stable".to_owned()),
            eol_message: None,
            verified: true,
            verified_website: Some("videolan.org".to_owned()),
            permissions: Some(Vec::new()),
        }],
        featured: true,
    }
}

fn sample_caret() -> AppEntry {
    AppEntry {
        id: AppId("org.hexmoss.Caret".to_owned()),
        name: "Caret".to_owned(),
        summary: "GPU-accelerated terminal emulator".to_owned(),
        description_markup: "<p>Terminal emulator built on Meridian's toolkit with split panes and low-latency input.</p>".to_owned(),
        developer: Some("sachesi".to_owned()),
        license: Some("GPL-3.0-or-later".to_owned()),
        age_rating: Some("All Ages".to_owned()),
        categories: vec![Category::Develop, Category::Utilities],
        icon: IconSource::Themed("utilities-terminal".to_owned()),
        screenshots: Vec::new(),
        releases: Vec::new(),
        links: AppLinks::default(),
        launchable_desktop_id: Some("org.hexmoss.Caret.desktop".to_owned()),
        origins: vec![OriginInfo {
            key: OriginKey::Native {
                package_name: "caret".to_owned(),
                repo: "copr:sachesi:meridian".to_owned(),
            },
            display_label: "System Package (Meridian)".to_owned(),
            installed: true,
            installed_version: Some("0.4.4".to_owned()),
            available_version: Some("0.4.4".to_owned()),
            download_size: Some(3_400_000),
            installed_size: Some(9_200_000),
            branch: None,
            eol_message: None,
            verified: false,
            verified_website: None,
            permissions: Some(Vec::new()),
        }],
        featured: false,
    }
}

fn sample_updates(native_available: bool, flatpak_available: bool) -> Vec<PendingUpdate> {
    let mut updates = Vec::new();
    if flatpak_available {
        updates.push(PendingUpdate {
            id: "flatpak:org.mozilla.firefox".to_owned(),
            app_id: Some(AppId("org.mozilla.firefox".to_owned())),
            origin: OriginKey::Flatpak {
                scope: FlatpakScope::System,
                remote: "flathub".to_owned(),
                ref_name: "app/org.mozilla.firefox/x86_64/stable".to_owned(),
            },
            name: "Firefox".to_owned(),
            summary: "Security fixes and Wayland improvements".to_owned(),
            icon: IconSource::Themed("firefox".to_owned()),
            old_version: Some("134.0".to_owned()),
            new_version: "135.0".to_owned(),
            latest_commit: None,
            download_size: Some(92_000_000),
            severity: UpdateSeverity::Security,
            changelog: Some("Addresses memory safety issues and updates codecs.".to_owned()),
            requires_restart: false,
            is_runtime: false,
        });
    }

    if native_available {
        updates.push(PendingUpdate {
            id: "native:kernel-core".to_owned(),
            app_id: None,
            origin: OriginKey::Native {
                package_name: "kernel-core".to_owned(),
                repo: "updates".to_owned(),
            },
            name: "kernel-core".to_owned(),
            summary: "Linux kernel security update".to_owned(),
            icon: IconSource::Fallback,
            old_version: Some("6.18.1".to_owned()),
            new_version: "6.18.2".to_owned(),
            latest_commit: None,
            download_size: Some(64_000_000),
            severity: UpdateSeverity::Security,
            changelog: Some("Security patches for DRM and networking.".to_owned()),
            requires_restart: true,
            is_runtime: false,
        });
        updates.push(PendingUpdate {
            id: "native:mesa-vulkan-drivers".to_owned(),
            app_id: None,
            origin: OriginKey::Native {
                package_name: "mesa-vulkan-drivers".to_owned(),
                repo: "updates".to_owned(),
            },
            name: "mesa-vulkan-drivers".to_owned(),
            summary: "Vulkan graphics drivers".to_owned(),
            icon: IconSource::Fallback,
            old_version: Some("26.1.0".to_owned()),
            new_version: "26.1.1".to_owned(),
            latest_commit: None,
            download_size: Some(28_000_000),
            severity: UpdateSeverity::Bugfix,
            changelog: None,
            requires_restart: false,
            is_runtime: false,
        });
    }

    updates
}

fn sample_runtimes() -> Vec<RuntimeEntry> {
    vec![
        RuntimeEntry {
            id: "org.freedesktop.Platform".to_owned(),
            name: "Freedesktop Platform".to_owned(),
            version: "25.08".to_owned(),
            branch: "25.08".to_owned(),
            remote: "flathub".to_owned(),
            scope: FlatpakScope::System,
            installed_size: 620_000_000,
            is_addon: false,
            unused: false,
        },
        RuntimeEntry {
            id: "org.freedesktop.Platform.GL.default".to_owned(),
            name: "Mesa Graphics Runtime".to_owned(),
            version: "25.08".to_owned(),
            branch: "25.08".to_owned(),
            remote: "flathub".to_owned(),
            scope: FlatpakScope::System,
            installed_size: 410_000_000,
            is_addon: true,
            unused: false,
        },
        RuntimeEntry {
            id: "org.freedesktop.Platform".to_owned(),
            name: "Freedesktop Platform (Old)".to_owned(),
            version: "23.08".to_owned(),
            branch: "23.08".to_owned(),
            remote: "flathub".to_owned(),
            scope: FlatpakScope::User,
            installed_size: 510_000_000,
            is_addon: false,
            unused: true,
        },
    ]
}

fn sample_repos(native_available: bool, flatpak_available: bool) -> Vec<RepoSource> {
    let mut repos = Vec::new();
    if flatpak_available {
        repos.push(RepoSource {
            id: "flathub".to_owned(),
            title: "Flathub".to_owned(),
            url: Some("https://dl.flathub.org/repo/".to_owned()),
            description: Some("Central repository of Flatpak applications".to_owned()),
            enabled: true,
            kind: RepoKind::Flatpak(FlatpakScope::System),
        });
    }
    if native_available {
        repos.push(RepoSource {
            id: "fedora".to_owned(),
            title: "Fedora".to_owned(),
            url: None,
            description: Some("Official distribution packages".to_owned()),
            enabled: true,
            kind: RepoKind::Native,
        });
        repos.push(RepoSource {
            id: "updates".to_owned(),
            title: "Fedora Updates".to_owned(),
            url: None,
            description: Some("Official distribution updates".to_owned()),
            enabled: true,
            kind: RepoKind::Native,
        });
    }
    repos
}

fn sample_system_packages() -> Vec<SystemPackage> {
    vec![
        SystemPackage {
            package_id: "ripgrep;14.1.1-1.fc45;x86_64;fedora".to_owned(),
            name: "ripgrep".to_owned(),
            version: "14.1.1".to_owned(),
            arch: "x86_64".to_owned(),
            repo: "fedora".to_owned(),
            summary: "Line-oriented search tool that recursively searches directories".to_owned(),
            installed: false,
            download_size: Some(1_850_000),
        },
        SystemPackage {
            package_id: "fd-find;10.2.0-1.fc45;x86_64;fedora".to_owned(),
            name: "fd-find".to_owned(),
            version: "10.2.0".to_owned(),
            arch: "x86_64".to_owned(),
            repo: "fedora".to_owned(),
            summary: "Simple, fast and user-friendly alternative to find".to_owned(),
            installed: true,
            download_size: Some(1_200_000),
        },
    ]
}
