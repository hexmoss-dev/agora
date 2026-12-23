use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    pin::pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use futures_util::{StreamExt, future::Either};
use meridian_loop::bus::{self, Properties};
use serde::{Deserialize, Serialize};
use zbus::{
    Connection,
    zvariant::{OwnedObjectPath, OwnedValue},
};

use crate::{
    catalog::NativePackageState,
    i18n::active_locale,
    model::{
        ActiveJob, BackendAvailability, BackendError, IconSource, JobKind, JobPhase,
        OfflineUpdateState, OriginKey, PendingUpdate, RepoKind, RepoSource, SystemPackage,
        UpdateSeverity,
    },
    tr,
};

pub const PK_SERVICE: &str = "org.freedesktop.PackageKit";
pub const PK_PATH: &str = "/org/freedesktop/PackageKit";
pub const PK_IFACE: &str = "org.freedesktop.PackageKit";
pub const PK_TX_IFACE: &str = "org.freedesktop.PackageKit.Transaction";
pub const PK_OFFLINE_IFACE: &str = "org.freedesktop.PackageKit.Offline";

pub const FILTER_NONE: u64 = 0;
pub const FILTER_INSTALLED: u64 = 1 << 2;
pub const FILTER_NOT_INSTALLED: u64 = 1 << 3;
pub const FILTER_NEWEST: u64 = 1 << 16;
pub const FILTER_ARCH: u64 = 1 << 18;

pub const TX_FLAG_NONE: u64 = 0;
pub const TX_FLAG_ONLY_TRUSTED: u64 = 1 << 1;
pub const TX_FLAG_SIMULATE: u64 = 1 << 2;
pub const TX_FLAG_ONLY_DOWNLOAD: u64 = 1 << 3;

const INFO_INSTALLED: u32 = 1;
const INFO_ENHANCEMENT: u32 = 4;
const INFO_BUGFIX: u32 = 6;
const INFO_IMPORTANT: u32 = 7;
const INFO_SECURITY: u32 = 8;
const INFO_REMOVING: u32 = 13;
const INFO_CRITICAL: u32 = 26;

const RESTART_SYSTEM: u32 = 4;
const RESTART_SECURITY_SYSTEM: u32 = 6;

const EXIT_SUCCESS: u32 = 1;
const EXIT_CANCELLED: u32 = 3;
const EXIT_CANCELLED_PRIORITY: u32 = 9;

const ERR_NO_NETWORK: u32 = 2;
const ERR_PACKAGE_NOT_FOUND: u32 = 8;
const ERR_TRANSACTION_CANCELLED: u32 = 17;
const ERR_NOT_AUTHORIZED: u32 = 48;

const STATUS_WAIT: u32 = 1;
const STATUS_DOWNLOAD: u32 = 8;
const STATUS_WAITING_FOR_LOCK: u32 = 30;
const STATUS_WAITING_FOR_AUTH: u32 = 31;

const RESOLVE_CHUNK_SIZE: usize = 250;
// Bounds signal accumulation against pathological or flooding daemon responses.
const MAX_PK_PACKAGES: usize = 100_000;
const MAX_PK_REPOS: usize = 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct OfflineAckState {
    acknowledged: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedPackageId {
    pub name: String,
    pub version: String,
    pub arch: String,
    pub repo: String,
    pub installed_hint: bool,
}

pub fn parse_package_id(package_id: &str) -> Option<ParsedPackageId> {
    let mut parts = package_id.splitn(4, ';');
    let name = parts.next()?.trim();
    let version = parts.next()?.trim();
    let arch = parts.next()?.trim();
    let data = parts.next()?.trim();
    if name.is_empty() {
        return None;
    }
    let (installed_hint, repo) = if let Some(rest) = data.strip_prefix("installed:") {
        (true, rest)
    } else if data == "installed" {
        (true, "")
    } else {
        (false, data)
    };
    Some(ParsedPackageId {
        name: name.to_owned(),
        version: version.to_owned(),
        arch: arch.to_owned(),
        repo: repo.to_owned(),
        installed_hint,
    })
}

pub fn map_pk_severity(info: u32) -> UpdateSeverity {
    match info {
        INFO_SECURITY => UpdateSeverity::Security,
        INFO_IMPORTANT | INFO_CRITICAL => UpdateSeverity::Critical,
        INFO_BUGFIX => UpdateSeverity::Bugfix,
        INFO_ENHANCEMENT => UpdateSeverity::Enhancement,
        _ => UpdateSeverity::Normal,
    }
}

pub fn map_pk_error(code: u32, details: &str) -> BackendError {
    match code {
        ERR_NOT_AUTHORIZED => BackendError::AuthorizationDenied,
        ERR_TRANSACTION_CANCELLED => BackendError::Canceled,
        ERR_NO_NETWORK => BackendError::Network(details.to_owned()),
        ERR_PACKAGE_NOT_FOUND => BackendError::NotFound(details.to_owned()),
        _ => BackendError::Failed(details.to_owned()),
    }
}

#[derive(Clone)]
pub struct PackageKitClient {
    bus: Connection,
}

#[derive(Default)]
struct TxOutcome {
    packages: Vec<(u32, String, String)>,
    repos: Vec<RepoSource>,
    update_details: HashMap<String, UpdateDetailRecord>,
    error: Option<(u32, String)>,
    exit_code: u32,
}

#[derive(Debug, Clone)]
struct UpdateDetailRecord {
    changelog: Option<String>,
    requires_restart: bool,
}

pub struct ProgressContext {
    pub job_id: u64,
    pub target_key: String,
    pub title: String,
    pub kind: JobKind,
    pub canceled: Arc<AtomicBool>,
    pub on_update: Box<dyn Fn(ActiveJob)>,
}

impl ProgressContext {
    fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }
}

impl PackageKitClient {
    pub async fn connect() -> Result<Self, BackendAvailability> {
        let bus = bus::system().await.map_err(|err| {
            BackendAvailability::Unavailable(format!("System D-Bus unavailable: {err}"))
        })?;
        let probe = bus
            .call_method(
                Some(PK_SERVICE),
                PK_PATH,
                Some(bus::PROPERTIES),
                "Get",
                &(PK_IFACE, "BackendName"),
            )
            .await;
        match probe {
            Ok(_) => Ok(Self { bus }),
            Err(err) => Err(BackendAvailability::Unavailable(format!(
                "PackageKit is unavailable ({err})"
            ))),
        }
    }

    pub async fn installed_packages(
        &self,
    ) -> Result<HashMap<String, NativePackageState>, BackendError> {
        let outcome = self
            .run_tx(false, true, None, None, |bus, path| async move {
                call_tx_void(&bus, &path, "GetPackages", &(FILTER_INSTALLED,), false).await
            })
            .await?;
        let mut map = HashMap::with_capacity(outcome.packages.len());
        for (info, pkg_id, _) in outcome.packages {
            if let Some(parsed) = parse_package_id(&pkg_id) {
                map.insert(
                    parsed.name.clone(),
                    NativePackageState {
                        package_name: parsed.name,
                        version: parsed.version,
                        repo: parsed.repo,
                        installed: info == INFO_INSTALLED || parsed.installed_hint,
                        size_bytes: None,
                    },
                );
            }
        }
        Ok(map)
    }

    pub async fn resolve_package_ids(
        &self,
        names: &[String],
        filter: u64,
    ) -> Result<Vec<(u32, String, String)>, BackendError> {
        let mut all = Vec::new();
        for chunk in names.chunks(RESOLVE_CHUNK_SIZE) {
            let owned: Vec<String> = chunk.to_vec();
            let outcome = self
                .run_tx(false, true, None, None, move |bus, path| {
                    let owned = owned.clone();
                    async move {
                        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
                        call_tx_void(&bus, &path, "Resolve", &(filter, refs), false).await
                    }
                })
                .await?;
            all.extend(outcome.packages);
        }
        Ok(all)
    }

    pub async fn search_names(
        &self,
        query: &str,
        tx_path_out: Option<async_channel::Sender<String>>,
    ) -> Result<Vec<SystemPackage>, BackendError> {
        let terms: Vec<String> = query
            .split_whitespace()
            .filter(|part| !part.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let outcome = self
            .run_tx(false, true, tx_path_out, None, move |bus, path| {
                let terms = terms.clone();
                async move {
                    let refs: Vec<&str> = terms.iter().map(String::as_str).collect();
                    call_tx_void(
                        &bus,
                        &path,
                        "SearchNames",
                        &(FILTER_NEWEST | FILTER_ARCH, refs),
                        false,
                    )
                    .await
                }
            })
            .await?;
        let mut results = Vec::new();
        for (info, pkg_id, summary) in outcome.packages {
            if let Some(parsed) = parse_package_id(&pkg_id) {
                results.push(SystemPackage {
                    package_id: pkg_id,
                    name: parsed.name,
                    version: parsed.version,
                    arch: parsed.arch,
                    repo: parsed.repo,
                    summary,
                    installed: info == INFO_INSTALLED || parsed.installed_hint,
                    download_size: None,
                });
            }
        }
        Ok(results)
    }

    pub async fn refresh_cache(&self, force: bool, background: bool) -> Result<(), BackendError> {
        self.run_tx(
            !background,
            background,
            None,
            None,
            move |bus, path| async move {
                call_tx_void(&bus, &path, "RefreshCache", &(force,), !background).await
            },
        )
        .await?;
        Ok(())
    }

    pub async fn list_updates(&self, background: bool) -> Result<Vec<PendingUpdate>, BackendError> {
        let outcome = self
            .run_tx(
                !background,
                background,
                None,
                None,
                |bus, path| async move {
                    call_tx_void(&bus, &path, "GetUpdates", &(FILTER_NONE,), false).await
                },
            )
            .await?;
        let pkg_ids: Vec<String> = outcome
            .packages
            .iter()
            .map(|(_, pkg_id, _)| pkg_id.clone())
            .collect();
        let details = if pkg_ids.is_empty() {
            HashMap::new()
        } else {
            self.fetch_update_details(&pkg_ids, background)
                .await
                .unwrap_or_default()
        };

        let mut updates = Vec::with_capacity(outcome.packages.len());
        for (info, pkg_id, summary) in outcome.packages {
            let Some(parsed) = parse_package_id(&pkg_id) else {
                continue;
            };
            let detail = details.get(&pkg_id);
            let origin = OriginKey::Native {
                package_name: parsed.name.clone(),
                repo: parsed.repo,
            };
            updates.push(PendingUpdate {
                id: pkg_id.clone(),
                app_id: None,
                origin,
                name: parsed.name,
                summary,
                icon: IconSource::Fallback,
                old_version: None,
                new_version: parsed.version,
                latest_commit: None,
                download_size: None,
                severity: map_pk_severity(info),
                changelog: detail.and_then(|d| d.changelog.clone()),
                requires_restart: detail.is_some_and(|d| d.requires_restart),
                is_runtime: false,
            });
        }
        Ok(updates)
    }

    async fn fetch_update_details(
        &self,
        pkg_ids: &[String],
        background: bool,
    ) -> Result<HashMap<String, UpdateDetailRecord>, BackendError> {
        let mut details = HashMap::with_capacity(pkg_ids.len());
        for chunk in pkg_ids.chunks(RESOLVE_CHUNK_SIZE) {
            let owned = chunk.to_vec();
            let outcome = self
                .run_tx(!background, background, None, None, move |bus, path| {
                    let owned = owned.clone();
                    async move {
                        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
                        call_tx_void(&bus, &path, "GetUpdateDetail", &(refs,), false).await
                    }
                })
                .await?;
            details.extend(outcome.update_details);
        }
        Ok(details)
    }

    pub async fn list_repos(&self) -> Result<Vec<RepoSource>, BackendError> {
        let outcome = self
            .run_tx(false, true, None, None, |bus, path| async move {
                call_tx_void(&bus, &path, "GetRepoList", &(FILTER_NONE,), false).await
            })
            .await?;
        Ok(outcome.repos)
    }

    pub async fn set_repo_enabled(&self, repo_id: &str, enabled: bool) -> Result<(), BackendError> {
        let id = repo_id.to_owned();
        self.run_tx(true, false, None, None, move |bus, path| {
            let id = id.clone();
            async move { call_tx_void(&bus, &path, "RepoEnable", &(id.as_str(), enabled), true).await }
        })
        .await?;
        Ok(())
    }

    pub async fn simulate_remove(&self, package_name: &str) -> Result<Vec<String>, BackendError> {
        let resolved = self
            .resolve_package_ids(&[package_name.to_owned()], FILTER_INSTALLED)
            .await?;
        let pkg_ids: Vec<String> = resolved.into_iter().map(|(_, id, _)| id).collect();
        if pkg_ids.is_empty() {
            return Ok(Vec::new());
        }
        let pkg_ids_for_sim = pkg_ids.clone();
        let outcome = self
            .run_tx(true, false, None, None, move |bus, path| {
                let pkg_ids = pkg_ids_for_sim.clone();
                async move {
                    let refs: Vec<&str> = pkg_ids.iter().map(String::as_str).collect();
                    call_tx_void(
                        &bus,
                        &path,
                        "RemovePackages",
                        &(TX_FLAG_SIMULATE, refs, true, true),
                        false,
                    )
                    .await
                }
            })
            .await?;
        let mut dependents: Vec<String> = Vec::new();
        for (info, pkg_id, _) in outcome.packages {
            if info == INFO_REMOVING
                && let Some(parsed) = parse_package_id(&pkg_id)
                && parsed.name != package_name
                && !dependents.contains(&parsed.name)
            {
                dependents.push(parsed.name);
            }
        }
        if dependents.is_empty()
            && let Ok(req_outcome) = self
                .run_tx(false, true, None, None, move |bus, path| {
                    let pkg_ids = pkg_ids.clone();
                    async move {
                        let refs: Vec<&str> = pkg_ids.iter().map(String::as_str).collect();
                        call_tx_void(
                            &bus,
                            &path,
                            "RequiredBy",
                            &(FILTER_INSTALLED, refs, true),
                            false,
                        )
                        .await
                    }
                })
                .await
        {
            for (_, pkg_id, _) in req_outcome.packages {
                if let Some(parsed) = parse_package_id(&pkg_id)
                    && parsed.name != package_name
                    && !dependents.contains(&parsed.name)
                {
                    dependents.push(parsed.name);
                }
            }
        }
        dependents.sort();
        Ok(dependents)
    }

    pub async fn install_package(
        &self,
        package_name: &str,
        tx_path_out: Option<async_channel::Sender<String>>,
        progress: Option<ProgressContext>,
    ) -> Result<(), BackendError> {
        if progress.as_ref().is_some_and(ProgressContext::is_canceled) {
            return Err(BackendError::Canceled);
        }
        let resolved = self
            .resolve_package_ids(
                &[package_name.to_owned()],
                FILTER_NOT_INSTALLED | FILTER_NEWEST | FILTER_ARCH,
            )
            .await?;
        if progress.as_ref().is_some_and(ProgressContext::is_canceled) {
            return Err(BackendError::Canceled);
        }
        let pkg_id = resolved
            .into_iter()
            .filter(|(info, id, _)| {
                *info != INFO_INSTALLED
                    && parse_package_id(id).is_none_or(|parsed| !parsed.installed_hint)
            })
            .map(|(_, id, _)| id)
            .next()
            .ok_or_else(|| BackendError::NotFound(package_name.to_owned()))?;
        self.run_tx(true, false, tx_path_out, progress, move |bus, path| {
            let pkg_id = pkg_id.clone();
            async move {
                call_tx_void(
                    &bus,
                    &path,
                    "InstallPackages",
                    &(TX_FLAG_ONLY_TRUSTED, vec![pkg_id.as_str()]),
                    true,
                )
                .await
            }
        })
        .await?;
        Ok(())
    }

    pub async fn remove_package(
        &self,
        package_name: &str,
        tx_path_out: Option<async_channel::Sender<String>>,
        progress: Option<ProgressContext>,
    ) -> Result<(), BackendError> {
        if progress.as_ref().is_some_and(ProgressContext::is_canceled) {
            return Err(BackendError::Canceled);
        }
        let resolved = self
            .resolve_package_ids(&[package_name.to_owned()], FILTER_INSTALLED)
            .await?;
        if progress.as_ref().is_some_and(ProgressContext::is_canceled) {
            return Err(BackendError::Canceled);
        }
        let pkg_ids: Vec<String> = resolved.into_iter().map(|(_, id, _)| id).collect();
        if pkg_ids.is_empty() {
            return Err(BackendError::NotFound(package_name.to_owned()));
        }
        self.run_tx(true, false, tx_path_out, progress, move |bus, path| {
            let pkg_ids = pkg_ids.clone();
            async move {
                let refs: Vec<&str> = pkg_ids.iter().map(String::as_str).collect();
                call_tx_void(
                    &bus,
                    &path,
                    "RemovePackages",
                    &(TX_FLAG_NONE, refs, true, true),
                    true,
                )
                .await
            }
        })
        .await?;
        Ok(())
    }

    pub async fn update_packages(
        &self,
        package_ids: &[String],
        only_download: bool,
        tx_path_out: Option<async_channel::Sender<String>>,
        progress: Option<ProgressContext>,
    ) -> Result<(), BackendError> {
        if package_ids.is_empty() {
            return Ok(());
        }
        let owned = package_ids.to_vec();
        let flags = if only_download {
            TX_FLAG_ONLY_DOWNLOAD | TX_FLAG_ONLY_TRUSTED
        } else {
            TX_FLAG_ONLY_TRUSTED
        };
        self.run_tx(true, false, tx_path_out, progress, move |bus, path| {
            let owned = owned.clone();
            async move {
                let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
                call_tx_void(&bus, &path, "UpdatePackages", &(flags, refs), true).await
            }
        })
        .await?;
        Ok(())
    }

    pub async fn install_local_file(
        &self,
        file_path: &str,
        tx_path_out: Option<async_channel::Sender<String>>,
        progress: Option<ProgressContext>,
    ) -> Result<(), BackendError> {
        let owned = file_path.to_owned();
        self.run_tx(true, false, tx_path_out, progress, move |bus, path| {
            let owned = owned.clone();
            async move {
                call_tx_void(
                    &bus,
                    &path,
                    "InstallFiles",
                    &(TX_FLAG_ONLY_TRUSTED, vec![owned.as_str()]),
                    true,
                )
                .await
            }
        })
        .await?;
        Ok(())
    }

    pub async fn cancel_transaction(&self, tx_path: &str) -> Result<(), BackendError> {
        self.bus
            .call_method(Some(PK_SERVICE), tx_path, Some(PK_TX_IFACE), "Cancel", &())
            .await
            .map(drop)
            .map_err(|err| BackendError::Failed(err.to_string()))
    }

    pub async fn offline_state(&self) -> OfflineUpdateState {
        let props = self
            .bus
            .call_method(
                Some(PK_SERVICE),
                PK_PATH,
                Some(bus::PROPERTIES),
                "GetAll",
                &(PK_OFFLINE_IFACE,),
            )
            .await
            .ok()
            .and_then(|reply| reply.body().deserialize::<(Properties,)>().ok())
            .map(|(props,)| props)
            .unwrap_or_default();

        let prepared = props
            .get("UpdatePrepared")
            .and_then(|val| bool::try_from(val).ok())
            .unwrap_or(false);
        if prepared {
            let count = self
                .bus
                .call_method(
                    Some(PK_SERVICE),
                    PK_PATH,
                    Some(PK_OFFLINE_IFACE),
                    "GetPrepared",
                    &(),
                )
                .await
                .ok()
                .and_then(|reply| reply.body().deserialize::<(Vec<String>,)>().ok())
                .map_or(1, |(items,)| items.len().max(1));
            return OfflineUpdateState::Prepared { count };
        }
        self.read_offline_results().await
    }

    async fn read_offline_results(&self) -> OfflineUpdateState {
        let Ok(reply) = self
            .bus
            .call_method(
                Some(PK_SERVICE),
                PK_PATH,
                Some(PK_OFFLINE_IFACE),
                "GetResults",
                &(),
            )
            .await
        else {
            return OfflineUpdateState::None;
        };
        let Ok((results,)) = reply.body().deserialize::<(Properties,)>() else {
            return OfflineUpdateState::None;
        };
        if results.is_empty() {
            return OfflineUpdateState::None;
        }
        let fingerprint = offline_result_fingerprint(&results);
        let ack_path = offline_ack_path();
        let ack = meridian_loop::off_thread(move || read_offline_ack(&ack_path))
            .await
            .unwrap_or_default();
        if ack.acknowledged.as_deref() == Some(fingerprint.as_str()) {
            return OfflineUpdateState::None;
        }
        let succeeded = results
            .get("Success")
            .and_then(|val| bool::try_from(val).ok())
            .unwrap_or(false);
        if succeeded {
            OfflineUpdateState::CompletedSuccess
        } else {
            let detail = results
                .get("ErrorDetails")
                .and_then(|val| String::try_from(val.try_clone().ok()?).ok())
                .filter(|text| !text.trim().is_empty())
                .unwrap_or_else(|| tr!("offline-update-failed-fallback"));
            OfflineUpdateState::CompletedError(detail)
        }
    }

    pub async fn trigger_offline_update(&self) -> Result<(), BackendError> {
        bus::ask_authorized::<()>(
            &self.bus,
            (PK_SERVICE, PK_PATH, PK_OFFLINE_IFACE),
            "Trigger",
            &("reboot",),
        )
        .await
        .map_err(|err| map_dbus_error(&err))
    }

    pub async fn clear_offline_results(&self) {
        if let Ok(reply) = self
            .bus
            .call_method(
                Some(PK_SERVICE),
                PK_PATH,
                Some(PK_OFFLINE_IFACE),
                "GetResults",
                &(),
            )
            .await
            && let Ok((results,)) = reply.body().deserialize::<(Properties,)>()
            && !results.is_empty()
        {
            let ack = OfflineAckState {
                acknowledged: Some(offline_result_fingerprint(&results)),
            };
            let path = offline_ack_path();
            match meridian_loop::off_thread(move || write_offline_ack(&path, &ack)).await {
                Ok(Ok(())) => {}
                Ok(Err(error)) => {
                    tracing::warn!("could not save offline update acknowledgment: {error}");
                }
                Err(_) => {
                    tracing::warn!("offline update acknowledgment worker panicked");
                }
            }
        }
        if let Err(error) = self
            .bus
            .call_method(
                Some(PK_SERVICE),
                PK_PATH,
                Some(PK_OFFLINE_IFACE),
                "ClearResults",
                &(),
            )
            .await
        {
            tracing::debug!("PackageKit ClearResults skipped: {error}");
        }
    }

    async fn run_tx<F, Fut>(
        &self,
        interactive: bool,
        background: bool,
        tx_path_out: Option<async_channel::Sender<String>>,
        progress: Option<ProgressContext>,
        invoke: F,
    ) -> Result<TxOutcome, BackendError>
    where
        F: FnOnce(Connection, String) -> Fut,
        Fut: std::future::Future<Output = Result<(), BackendError>>,
    {
        let (tx_path,): (OwnedObjectPath,) = self
            .bus
            .call_method(
                Some(PK_SERVICE),
                PK_PATH,
                Some(PK_IFACE),
                "CreateTransaction",
                &(),
            )
            .await
            .map_err(|err| map_dbus_error(&err))?
            .body()
            .deserialize()
            .map_err(|err| BackendError::Failed(err.to_string()))?;
        let path_str = tx_path.as_str().to_owned();

        if let Some(sender) = tx_path_out {
            let _ = sender.try_send(path_str.clone());
        }

        let tx_signals = bus::signals(&self.bus, (Some(PK_SERVICE), &path_str, PK_TX_IFACE), None)
            .await
            .map_err(|err| BackendError::Failed(err.to_string()))?;
        let prop_signals = bus::signals(
            &self.bus,
            (Some(PK_SERVICE), &path_str, bus::PROPERTIES),
            Some("PropertiesChanged"),
        )
        .await
        .map_err(|err| BackendError::Failed(err.to_string()))?;

        let mut hints = vec![
            if interactive {
                "interactive=true".to_owned()
            } else {
                "interactive=false".to_owned()
            },
            if background {
                "background=true".to_owned()
            } else {
                "background=false".to_owned()
            },
        ];
        if let Some(locale) = active_locale() {
            hints.push(format!("locale={locale}"));
        }
        let hint_refs: Vec<&str> = hints.iter().map(String::as_str).collect();
        if let Err(error) = self
            .bus
            .call_method(
                Some(PK_SERVICE),
                path_str.as_str(),
                Some(PK_TX_IFACE),
                "SetHints",
                &(hint_refs.as_slice(),),
            )
            .await
        {
            tracing::debug!("PackageKit SetHints failed: {error}");
        }

        invoke(self.bus.clone(), path_str).await?;

        collect_tx_signals(tx_signals, prop_signals, progress).await
    }
}

async fn call_tx_void<B: serde::Serialize + zbus::zvariant::DynamicType>(
    bus: &Connection,
    path: &str,
    method: &str,
    body: &B,
    allow_auth: bool,
) -> Result<(), BackendError> {
    if allow_auth {
        bus::ask_authorized::<()>(bus, (PK_SERVICE, path, PK_TX_IFACE), method, body)
            .await
            .map_err(|err| map_dbus_error(&err))
    } else {
        bus.call_method(Some(PK_SERVICE), path, Some(PK_TX_IFACE), method, body)
            .await
            .map(drop)
            .map_err(|err| map_dbus_error(&err))
    }
}

async fn collect_tx_signals(
    tx_signals: impl futures_util::Stream<Item = zbus::Message>,
    prop_signals: impl futures_util::Stream<Item = zbus::Message>,
    progress: Option<ProgressContext>,
) -> Result<TxOutcome, BackendError> {
    let mut tx_signals = pin!(tx_signals);
    let mut prop_signals = pin!(prop_signals);
    let mut outcome = TxOutcome::default();
    let mut pct: Option<f32> = None;
    let mut allow_cancel = true;
    let mut phase = JobPhase::Downloading;

    loop {
        match futures_util::future::select(tx_signals.next(), prop_signals.next()).await {
            Either::Left((Some(msg), _)) => {
                if handle_tx_signal(&msg, &mut outcome) {
                    break;
                }
            }
            Either::Right((Some(msg), _)) => {
                apply_tx_property_change(
                    &msg,
                    &mut pct,
                    &mut allow_cancel,
                    &mut phase,
                    progress.as_ref(),
                );
            }
            Either::Left((None, _)) | Either::Right((None, _)) => break,
        }
    }

    finalize_tx_outcome(outcome)
}

fn finalize_tx_outcome(mut outcome: TxOutcome) -> Result<TxOutcome, BackendError> {
    if matches!(outcome.exit_code, EXIT_CANCELLED | EXIT_CANCELLED_PRIORITY) {
        return Err(BackendError::Canceled);
    }
    if let Some((code, details)) = outcome.error.take() {
        return Err(map_pk_error(code, &details));
    }
    if outcome.exit_code == 0 {
        return Err(BackendError::Failed(
            "PackageKit transaction ended unexpectedly".to_owned(),
        ));
    }
    if outcome.exit_code != EXIT_SUCCESS {
        return Err(BackendError::Failed(format!(
            "PackageKit transaction ended with status {}",
            outcome.exit_code
        )));
    }
    Ok(outcome)
}

fn handle_tx_signal(msg: &zbus::Message, outcome: &mut TxOutcome) -> bool {
    let header = msg.header();
    let Some(member) = header.member() else {
        return false;
    };
    match member.as_str() {
        "Package" => {
            if outcome.packages.len() < MAX_PK_PACKAGES
                && let Some((info, pkg_id, summary)) = bus::body::<(u32, String, String)>(msg)
            {
                outcome.packages.push((info, pkg_id, summary));
            }
        }
        "RepoDetail" => {
            if outcome.repos.len() < MAX_PK_REPOS
                && let Some((repo_id, description, enabled)) =
                    bus::body::<(String, String, bool)>(msg)
            {
                let title = if description.trim().is_empty() {
                    repo_id.clone()
                } else {
                    description.clone()
                };
                outcome.repos.push(RepoSource {
                    id: repo_id,
                    title,
                    url: None,
                    description: Some(description),
                    enabled,
                    kind: RepoKind::Native,
                });
            }
        }
        "UpdateDetail" => {
            type UpdateDetailTuple = (
                String,
                Vec<String>,
                Vec<String>,
                Vec<String>,
                Vec<String>,
                Vec<String>,
                u32,
                String,
                String,
                u32,
                String,
                String,
            );
            if let Some(detail) = bus::body::<UpdateDetailTuple>(msg) {
                let changelog = if detail.7.trim().is_empty() {
                    (!detail.8.trim().is_empty()).then_some(detail.8)
                } else {
                    Some(detail.7)
                };
                let requires_restart = matches!(detail.6, RESTART_SYSTEM | RESTART_SECURITY_SYSTEM);
                outcome.update_details.insert(
                    detail.0,
                    UpdateDetailRecord {
                        changelog,
                        requires_restart,
                    },
                );
            }
        }
        "ErrorCode" => {
            if let Some((code, details)) = bus::body::<(u32, String)>(msg) {
                outcome.error = Some((code, details));
            }
        }
        "Finished" => {
            if let Some((exit, _runtime)) = bus::body::<(u32, u32)>(msg) {
                outcome.exit_code = exit;
            }
            return true;
        }
        "Destroy" => {
            return true;
        }
        _ => {}
    }
    false
}

fn apply_tx_property_change(
    msg: &zbus::Message,
    pct: &mut Option<f32>,
    allow_cancel: &mut bool,
    phase: &mut JobPhase,
    progress: Option<&ProgressContext>,
) {
    let Some((iface, changed, _)) = bus::body::<(String, Properties, Vec<String>)>(msg) else {
        return;
    };
    if iface != PK_TX_IFACE {
        return;
    }
    if let Some(val) = changed.get("Percentage").and_then(as_u32) {
        *pct = (val <= 100).then(|| (val as f32) / 100.0);
    }
    if let Some(val) = changed
        .get("AllowCancel")
        .and_then(|v| bool::try_from(v).ok())
    {
        *allow_cancel = val;
    }
    if let Some(status) = changed.get("Status").and_then(as_u32) {
        *phase = map_pk_status_phase(status);
    }
    if let Some(ctx) = progress
        && !ctx.is_canceled()
    {
        (ctx.on_update)(ActiveJob {
            id: ctx.job_id,
            target_key: ctx.target_key.clone(),
            title: ctx.title.clone(),
            kind: ctx.kind,
            phase: *phase,
            progress: *pct,
            status_text: ctx.title.clone(),
            allow_cancel: *allow_cancel,
        });
    }
}

fn map_pk_status_phase(status: u32) -> JobPhase {
    match status {
        STATUS_WAIT | STATUS_WAITING_FOR_LOCK => JobPhase::Queued,
        STATUS_DOWNLOAD => JobPhase::Downloading,
        STATUS_WAITING_FOR_AUTH => JobPhase::Authorizing,
        _ => JobPhase::Applying,
    }
}

fn as_u32(val: &OwnedValue) -> Option<u32> {
    u32::try_from(val).ok()
}

fn map_dbus_error(error: &zbus::Error) -> BackendError {
    let text = error.to_string();
    if text.contains("NotAuthorized") || text.contains("org.freedesktop.PolicyKit") {
        BackendError::AuthorizationDenied
    } else if text.contains("ServiceUnknown") || text.contains("NameHasNoOwner") {
        BackendError::Unavailable(text)
    } else {
        BackendError::Failed(text)
    }
}

fn offline_result_fingerprint(results: &Properties) -> String {
    use std::fmt::Write as _;

    let mut keys: Vec<&str> = results.keys().map(String::as_str).collect();
    keys.sort_unstable();
    let mut summary = String::new();
    for key in keys {
        if let Some(val) = results.get(key) {
            let _ = write!(summary, "{key}={val:?};");
        }
    }
    summary
}

fn offline_ack_path() -> PathBuf {
    meridian_dirs::state_home()
        .join("agora")
        .join("offline-result.toml")
}

fn read_offline_ack(path: &Path) -> OfflineAckState {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_offline_ack(path: &Path, state: &OfflineAckState) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let encoded = toml::to_string(state).map_err(std::io::Error::other)?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(encoded.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|err| err.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_packagekit_package_ids() {
        let installed = parse_package_id("ripgrep;14.1.1-1.fc45;x86_64;installed:fedora")
            .expect("installed id");
        assert_eq!(installed.name, "ripgrep");
        assert_eq!(installed.version, "14.1.1-1.fc45");
        assert_eq!(installed.arch, "x86_64");
        assert_eq!(installed.repo, "fedora");
        assert!(installed.installed_hint);

        let available =
            parse_package_id("blender;4.3.1-2.fc45;x86_64;updates").expect("available id");
        assert_eq!(available.repo, "updates");
        assert!(!available.installed_hint);
        assert!(parse_package_id(";bad").is_none());
    }

    #[test]
    fn matches_packagekit_protocol_enum_values() {
        assert_eq!(FILTER_INSTALLED, 1 << 2);
        assert_eq!(FILTER_NOT_INSTALLED, 1 << 3);
        assert_eq!(TX_FLAG_ONLY_TRUSTED, 1 << 1);
        assert_eq!(TX_FLAG_SIMULATE, 1 << 2);
        assert_eq!(TX_FLAG_ONLY_DOWNLOAD, 1 << 3);
        assert_eq!(INFO_REMOVING, 13);
        assert_eq!(INFO_CRITICAL, 26);
        assert_eq!(ERR_NO_NETWORK, 2);
        assert_eq!(ERR_PACKAGE_NOT_FOUND, 8);
        assert_eq!(ERR_TRANSACTION_CANCELLED, 17);
        assert_eq!(ERR_NOT_AUTHORIZED, 48);
        assert_eq!(map_pk_status_phase(30), JobPhase::Queued);
        assert_eq!(map_pk_status_phase(31), JobPhase::Authorizing);
        assert_eq!(map_pk_status_phase(29), JobPhase::Applying);
    }

    #[test]
    fn maps_packagekit_severities_and_errors() {
        assert_eq!(map_pk_severity(INFO_SECURITY), UpdateSeverity::Security);
        assert_eq!(map_pk_severity(INFO_IMPORTANT), UpdateSeverity::Critical);
        assert_eq!(map_pk_severity(INFO_CRITICAL), UpdateSeverity::Critical);
        assert_eq!(map_pk_severity(INFO_BUGFIX), UpdateSeverity::Bugfix);
        assert_eq!(
            map_pk_error(ERR_NOT_AUTHORIZED, "denied"),
            BackendError::AuthorizationDenied
        );
        assert_eq!(
            map_pk_error(ERR_TRANSACTION_CANCELLED, "canceled"),
            BackendError::Canceled
        );
        assert_eq!(
            map_pk_error(ERR_NO_NETWORK, "offline"),
            BackendError::Network("offline".to_owned())
        );
        assert_eq!(
            map_pk_error(ERR_PACKAGE_NOT_FOUND, "missing"),
            BackendError::NotFound("missing".to_owned())
        );
    }

    #[test]
    fn incomplete_or_destroyed_transaction_fails_instead_of_succeeding() {
        let err = finalize_tx_outcome(TxOutcome::default())
            .err()
            .expect("exit_code 0 must fail");
        assert!(matches!(err, BackendError::Failed(_)));

        let canceled = finalize_tx_outcome(TxOutcome {
            exit_code: EXIT_CANCELLED_PRIORITY,
            ..TxOutcome::default()
        })
        .err()
        .expect("priority cancel must fail as Canceled");
        assert_eq!(canceled, BackendError::Canceled);

        let ok = finalize_tx_outcome(TxOutcome {
            exit_code: EXIT_SUCCESS,
            ..TxOutcome::default()
        });
        assert!(ok.is_ok());
    }

    #[test]
    fn persists_offline_result_acknowledgment() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("offline-result.toml");
        let ack = OfflineAckState {
            acknowledged: Some("Success=true;".to_owned()),
        };
        write_offline_ack(&path, &ack).expect("write ack");
        assert_eq!(read_offline_ack(&path), ack);
    }
}
