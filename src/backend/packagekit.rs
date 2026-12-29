mod offline;
#[cfg(test)]
mod tests;
mod transaction;

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use futures_util::StreamExt;
use meridian_loop::bus;
use zbus::{Connection, DynamicType, OwnedObjectPath};

use crate::{
    catalog::NativePackageState,
    i18n::active_locale,
    model::{
        ActiveJob, BackendAvailability, BackendError, IconSource, JobKind, OriginKey,
        PendingUpdate, RepoSource, SystemPackage, UpdateSeverity,
    },
};

use transaction::{TxOutcome, UpdateDetailRecord, collect_tx_signals};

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

const ERR_NO_NETWORK: u32 = 2;
const ERR_PACKAGE_NOT_FOUND: u32 = 8;
const ERR_TRANSACTION_CANCELLED: u32 = 17;
const ERR_NOT_AUTHORIZED: u32 = 48;

const RESOLVE_CHUNK_SIZE: usize = 250;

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

        let mut owners = std::pin::pin!(
            bus::owners(&self.bus, PK_SERVICE)
                .await
                .map_err(|err| BackendError::Failed(err.to_string()))?
        );
        let initial_owner = owners
            .next()
            .await
            .flatten()
            .ok_or_else(|| BackendError::Unavailable("PackageKit is unavailable".to_owned()))?;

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

        collect_tx_signals(tx_signals, prop_signals, owners, &initial_owner, progress).await
    }
}

async fn call_tx_void<B: serde::Serialize + DynamicType>(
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

fn map_dbus_error(error: &zbus::Error) -> BackendError {
    let text = error.to_string();
    let error_name = bus::error_name(error);
    let name = error_name.as_deref().unwrap_or_default();
    if name.contains("NotAuthorized")
        || name.contains("org.freedesktop.PolicyKit")
        || text.contains("NotAuthorized")
        || text.contains("org.freedesktop.PolicyKit")
    {
        BackendError::AuthorizationDenied
    } else if matches!(
        name,
        "org.freedesktop.DBus.Error.ServiceUnknown" | "org.freedesktop.DBus.Error.NameHasNoOwner"
    ) || text.contains("ServiceUnknown")
        || text.contains("NameHasNoOwner")
    {
        BackendError::Unavailable(text)
    } else {
        BackendError::Failed(text)
    }
}
