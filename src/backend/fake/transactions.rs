use crate::{
    backend::BackendEvent,
    model::{
        ActiveJob, AppId, BackendError, FlatpakScope, JobKind, JobPhase, LocalPackageInfo,
        OfflineUpdateState, OriginKey, PendingUpdate, RepoKind, RepoSource, SourceKind,
    },
};

use super::FakeState;

impl FakeState {
    pub(super) async fn run_install(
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

    pub(super) async fn run_remove(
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

    pub(super) async fn run_single_update(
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

    pub(super) async fn run_update_all(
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

    pub(super) async fn run_system_updates(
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

    pub(super) async fn cancel_job(
        &mut self,
        job_id: u64,
        tx: &async_channel::Sender<BackendEvent>,
    ) {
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

    pub(super) async fn toggle_repo(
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

    pub(super) async fn add_flatpak_remote(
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

    pub(super) async fn run_install_local(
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
