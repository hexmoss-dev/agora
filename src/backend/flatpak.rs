use std::{
    collections::HashSet,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use crate::{
    backend::{
        flatpak_dl::{
            self, Installation, ProgressSnapshot, RefKind, Transaction, TransactionHooks,
        },
        permissions::parse_flatpak_permissions,
    },
    catalog::{
        FlatpakInstalledState,
        media::{MAX_DESCRIPTOR_BYTES, download_https_bounded, validate_media_url},
    },
    model::{
        ActiveJob, AppId, BackendAvailability, BackendError, FlatpakScope, IconSource, JobKind,
        JobPhase, LocalFileKind, LocalPackageInfo, OriginKey, PendingUpdate, RepoKind, RepoSource,
        RuntimeEntry, UpdateSeverity,
    },
};

const PROGRESS_INTERVAL_MS: u32 = 100;

pub fn availability() -> BackendAvailability {
    flatpak_dl::availability()
}

pub fn is_available() -> bool {
    flatpak_dl::api().is_ok()
}

pub fn open_installation(scope: FlatpakScope) -> Result<Installation, BackendError> {
    let api = flatpak_dl::api().map_err(|reason| BackendError::Unavailable(reason.to_owned()))?;
    let result = match scope {
        FlatpakScope::User => Installation::open_user(api),
        FlatpakScope::System => Installation::open_system(api),
    };
    result.map_err(|err| BackendError::Unavailable(format!("Flatpak {scope:?}: {err}")))
}

pub fn list_installed() -> (Vec<FlatpakInstalledState>, Vec<RuntimeEntry>) {
    if !is_available() {
        return (Vec::new(), Vec::new());
    }
    let mut apps = Vec::new();
    let mut runtimes = Vec::new();

    for scope in [FlatpakScope::User, FlatpakScope::System] {
        let Ok(inst) = open_installation(scope) else {
            continue;
        };
        let unused_refs: HashSet<String> = inst
            .list_unused_ref_names(None)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let Ok(refs) = inst.list_installed_refs() else {
            continue;
        };
        for item in refs {
            match item.kind {
                RefKind::App => {
                    let permissions = item
                        .metadata_ini
                        .as_deref()
                        .map(parse_flatpak_permissions)
                        .unwrap_or_default();
                    let name = item
                        .appdata_name
                        .filter(|val| !val.is_empty())
                        .unwrap_or_else(|| item.name.clone());
                    apps.push(FlatpakInstalledState {
                        app_id: AppId::normalized(&item.name),
                        name,
                        summary: item.appdata_summary.unwrap_or_default(),
                        scope,
                        remote: item.origin,
                        ref_name: item.ref_name,
                        branch: item.branch,
                        version: item.appdata_version.filter(|val| !val.is_empty()),
                        installed_size: item.installed_size,
                        eol: item.eol,
                        permissions,
                    });
                }
                RefKind::Runtime => {
                    let name = item
                        .appdata_name
                        .filter(|val| !val.is_empty())
                        .unwrap_or_else(|| item.name.clone());
                    let is_addon = item.name.contains(".Locale")
                        || item.name.contains(".GL.")
                        || item.name.contains(".Extension.")
                        || item.name.contains(".Theme.");
                    let unused = unused_refs.contains(&item.ref_name);
                    runtimes.push(RuntimeEntry {
                        id: item.name,
                        name,
                        version: item
                            .appdata_version
                            .filter(|val| !val.is_empty())
                            .unwrap_or_else(|| item.branch.clone()),
                        branch: item.branch,
                        remote: item.origin,
                        scope,
                        installed_size: item.installed_size,
                        is_addon,
                        unused,
                    });
                }
                RefKind::Other => {}
            }
        }
    }

    (apps, runtimes)
}

pub fn list_remotes() -> Vec<RepoSource> {
    if !is_available() {
        return Vec::new();
    }
    let mut repos = Vec::new();
    for scope in [FlatpakScope::User, FlatpakScope::System] {
        let Ok(inst) = open_installation(scope) else {
            continue;
        };
        let Ok(remotes) = inst.list_remotes() else {
            continue;
        };
        for remote in remotes {
            let title = remote
                .title
                .filter(|val| !val.is_empty())
                .unwrap_or_else(|| remote.id.clone());
            repos.push(RepoSource {
                id: remote.id,
                title,
                url: remote.url,
                description: remote.comment.or(remote.description),
                enabled: !remote.disabled,
                kind: RepoKind::Flatpak(scope),
            });
        }
    }
    repos
}

pub fn list_updates(refresh_appstream: bool) -> Vec<PendingUpdate> {
    if !is_available() {
        return Vec::new();
    }
    let mut updates = Vec::new();
    for scope in [FlatpakScope::User, FlatpakScope::System] {
        let Ok(inst) = open_installation(scope) else {
            continue;
        };
        if refresh_appstream {
            refresh_installation_appstream(&inst);
        }
        let Ok(refs) = inst.list_refs_for_update() else {
            continue;
        };
        for item in refs {
            let download_size = (!item.origin.is_empty())
                .then(|| {
                    inst.fetch_remote_download_size(
                        &item.origin,
                        item.kind,
                        &item.name,
                        item.arch.as_deref(),
                        Some(&item.branch),
                    )
                })
                .flatten();
            let is_runtime = item.kind == RefKind::Runtime;
            let name = item
                .appdata_name
                .filter(|val| !val.is_empty())
                .unwrap_or_else(|| item.name.clone());
            let new_version = item.latest_commit.map_or_else(
                || item.branch.clone(),
                |commit| commit.chars().take(8).collect(),
            );
            let origin = OriginKey::Flatpak {
                scope,
                remote: item.origin,
                ref_name: item.ref_name,
            };
            updates.push(PendingUpdate {
                id: origin.stable_id(),
                app_id: (!is_runtime).then(|| AppId::normalized(&item.name)),
                origin,
                name,
                summary: item.appdata_summary.unwrap_or_default(),
                icon: if is_runtime {
                    IconSource::Fallback
                } else {
                    IconSource::Themed(item.name)
                },
                old_version: item.appdata_version.filter(|val| !val.is_empty()),
                new_version,
                download_size,
                severity: UpdateSeverity::Normal,
                changelog: None,
                requires_restart: false,
                is_runtime,
            });
        }
    }
    updates
}

fn refresh_installation_appstream(inst: &Installation) {
    let Ok(remotes) = inst.list_remotes() else {
        return;
    };
    for remote in remotes {
        if remote.disabled {
            continue;
        }
        if let Err(error) = inst.update_appstream(&remote.id) {
            tracing::debug!("flatpak appstream update failed for {}: {error}", remote.id);
        }
    }
}

pub struct TransactionSpec {
    pub job_id: u64,
    pub target_key: String,
    pub title: String,
    pub kind: JobKind,
    pub scope: FlatpakScope,
    pub action: FlatpakAction,
}

pub enum FlatpakAction {
    Install {
        remote: String,
        ref_name: String,
    },
    Uninstall {
        ref_name: String,
        app_id_for_data: Option<String>,
    },
    UpdateRefs(Vec<String>),
    InstallLocal(LocalPackageInfo),
    RemoveUnused,
}

pub fn run_transaction(
    spec: &TransactionSpec,
    cancellable: &gio::Cancellable,
    on_progress: impl Fn(ActiveJob) + Send + Sync + 'static,
) -> Result<String, BackendError> {
    if let FlatpakAction::InstallLocal(ref info) = spec.action
        && info.kind == LocalFileKind::FlatpakRepo
    {
        return add_remote_from_file(spec.scope, &info.path, &info.name);
    }

    let inst = open_installation(spec.scope)?;
    let tx = Transaction::for_installation(&inst, Some(cancellable))
        .map_err(|err| map_glib_error(&err))?;
    tx.add_default_dependency_sources();

    let delete_data_app = populate_transaction(&inst, &tx, &spec.action, cancellable)?;
    if tx.is_empty() {
        return Ok(format!("{} is already up to date", spec.title));
    }

    let continue_on_error =
        matches!(spec.action, FlatpakAction::UpdateRefs(ref refs) if refs.len() > 1);
    wire_transaction_signals(&tx, spec, continue_on_error, on_progress);

    tx.run(Some(cancellable))
        .map_err(|err| map_glib_error(&err))?;

    if let Some(app_id) = delete_data_app
        && let Err(error) = delete_app_data_dir(&app_id)
    {
        tracing::warn!("failed to remove app data for {app_id}: {error}");
    }

    Ok(match spec.kind {
        JobKind::Install | JobKind::InstallLocal => format!("{} installed", spec.title),
        JobKind::Remove => format!("{} uninstalled", spec.title),
        JobKind::RemoveUnused => "Unused runtimes removed".to_owned(),
        _ => format!("{} updated", spec.title),
    })
}

fn populate_transaction(
    inst: &Installation,
    tx: &Transaction,
    action: &FlatpakAction,
    cancellable: &gio::Cancellable,
) -> Result<Option<String>, BackendError> {
    match action {
        FlatpakAction::Install { remote, ref_name } => {
            tx.add_install(remote, ref_name)
                .map_err(|err| map_glib_error(&err))?;
            Ok(None)
        }
        FlatpakAction::Uninstall {
            ref_name,
            app_id_for_data,
        } => {
            tx.add_uninstall(ref_name)
                .map_err(|err| map_glib_error(&err))?;
            Ok(app_id_for_data.clone())
        }
        FlatpakAction::UpdateRefs(refs) => {
            for ref_name in refs {
                tx.add_update(ref_name)
                    .map_err(|err| map_glib_error(&err))?;
            }
            Ok(None)
        }
        FlatpakAction::InstallLocal(info) => {
            add_local_install_op(tx, info)?;
            Ok(None)
        }
        FlatpakAction::RemoveUnused => {
            let unused = inst
                .list_unused_ref_names(Some(cancellable))
                .map_err(|err| map_glib_error(&err))?;
            for ref_name in unused {
                let _ = tx.add_uninstall(&ref_name);
            }
            Ok(None)
        }
    }
}

fn add_local_install_op(tx: &Transaction, info: &LocalPackageInfo) -> Result<(), BackendError> {
    match info.kind {
        LocalFileKind::FlatpakRef => {
            let raw = read_bounded_descriptor(&info.path)?;
            tx.add_install_flatpakref(raw)
                .map_err(|err| map_glib_error(&err))
        }
        LocalFileKind::FlatpakBundle => tx
            .add_install_bundle(&info.path)
            .map_err(|err| map_glib_error(&err)),
        _ => Err(BackendError::InvalidInput("Not a Flatpak file".to_owned())),
    }
}

fn wire_transaction_signals(
    tx: &Transaction,
    spec: &TransactionSpec,
    continue_on_error: bool,
    on_progress: impl Fn(ActiveJob) + Send + Sync + 'static,
) {
    let progress_cb = Arc::new(on_progress);
    let total_ops = Arc::new(AtomicUsize::new(1));
    let completed_ops = Arc::new(AtomicUsize::new(0));

    let total_for_ready = Arc::clone(&total_ops);
    let on_ready = Arc::new(move |count: usize| {
        total_for_ready.store(count.max(1), Ordering::Relaxed);
    });

    let total_for_prog = Arc::clone(&total_ops);
    let done_for_prog = Arc::clone(&completed_ops);
    let job_id = spec.job_id;
    let target_key = spec.target_key.clone();
    let title = spec.title.clone();
    let kind = spec.kind;
    let on_snapshot = Arc::new(move |snap: ProgressSnapshot| {
        let step_count = total_for_prog.load(Ordering::Relaxed).max(1) as f32;
        let finished = done_for_prog.load(Ordering::Relaxed) as f32;
        let op_frac = (snap.progress.clamp(0, 100) as f32) / 100.0;
        let overall = ((finished + op_frac) / step_count).clamp(0.0, 1.0);
        let status_text = snap.status.unwrap_or_else(|| title.clone());
        progress_cb(ActiveJob {
            id: job_id,
            target_key: target_key.clone(),
            title: title.clone(),
            kind,
            phase: if snap.estimating {
                JobPhase::Downloading
            } else {
                JobPhase::Applying
            },
            progress: Some(overall),
            status_text,
            allow_cancel: true,
        });
    });

    let done_for_finish = Arc::clone(&completed_ops);
    let on_operation_done = Arc::new(move || {
        done_for_finish.fetch_add(1, Ordering::Relaxed);
    });

    tx.connect_signals(TransactionHooks {
        update_interval_ms: PROGRESS_INTERVAL_MS,
        on_ready,
        on_progress: on_snapshot,
        on_operation_done,
        continue_on_error,
    });
}

pub fn toggle_remote(scope: FlatpakScope, name: &str, enabled: bool) -> Result<(), BackendError> {
    let inst = open_installation(scope)?;
    inst.toggle_remote(name, enabled)
        .map_err(|err| map_glib_error(&err))
}

pub fn add_remote(scope: FlatpakScope, name: &str, url: &str) -> Result<(), BackendError> {
    let trimmed_name = name.trim();
    if trimmed_name.is_empty()
        || !trimmed_name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    {
        return Err(BackendError::InvalidInput(
            "Remote name may contain only letters, digits, '.', '-', and '_'".to_owned(),
        ));
    }
    let validated =
        validate_media_url(url).map_err(|err| BackendError::InvalidInput(err.to_string()))?;
    let inst = open_installation(scope)?;
    let is_repo_file = Path::new(validated.path())
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("flatpakrepo"));
    if is_repo_file {
        let bytes = download_https_bounded(validated.as_str(), MAX_DESCRIPTOR_BYTES)
            .map_err(|err| BackendError::Network(err.to_string()))?;
        inst.add_remote_bytes(trimmed_name, bytes)
            .map_err(|err| map_glib_error(&err))
    } else {
        inst.add_remote_url(trimmed_name, validated.as_str())
            .map_err(|err| map_glib_error(&err))
    }
}

pub fn remove_remote(scope: FlatpakScope, name: &str) -> Result<(), BackendError> {
    let inst = open_installation(scope)?;
    inst.remove_remote(name).map_err(|err| map_glib_error(&err))
}

fn add_remote_from_file(
    scope: FlatpakScope,
    path: &Path,
    name: &str,
) -> Result<String, BackendError> {
    let bytes = read_bounded_descriptor(path)?;
    let inst = open_installation(scope)?;
    inst.add_remote_bytes(name, bytes)
        .map_err(|err| map_glib_error(&err))?;
    Ok(format!("{name} added"))
}

fn read_bounded_descriptor(path: &Path) -> Result<Vec<u8>, BackendError> {
    let file = File::open(path).map_err(|err| BackendError::InvalidInput(err.to_string()))?;
    let meta = file
        .metadata()
        .map_err(|err| BackendError::InvalidInput(err.to_string()))?;
    if !meta.is_file() {
        return Err(BackendError::InvalidInput(format!(
            "{} is not a regular file",
            path.display()
        )));
    }
    let mut buf = Vec::new();
    file.take(MAX_DESCRIPTOR_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|err| BackendError::InvalidInput(err.to_string()))?;
    if buf.len() as u64 > MAX_DESCRIPTOR_BYTES {
        return Err(BackendError::InvalidInput(format!(
            "{} exceeds 1 MB descriptor limit",
            path.display()
        )));
    }
    Ok(buf)
}

fn delete_app_data_dir(app_id: &str) -> std::io::Result<()> {
    if !is_safe_app_id(app_id) {
        return Ok(());
    }
    let dir: PathBuf = meridian_dirs::home().join(".var").join("app").join(app_id);
    if let Ok(meta) = fs::symlink_metadata(&dir)
        && meta.file_type().is_dir()
    {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

pub fn is_safe_app_id(app_id: &str) -> bool {
    !app_id.is_empty()
        && app_id.contains('.')
        && !app_id.contains("..")
        && app_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
}

fn map_glib_error(error: &glib::Error) -> BackendError {
    if error.matches(gio::IOErrorEnum::Cancelled) {
        return BackendError::Canceled;
    }
    let text = error.message().to_owned();
    if text.to_lowercase().contains("not authorized") {
        BackendError::AuthorizationDenied
    } else {
        BackendError::Failed(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_app_id_before_data_deletion() {
        assert!(is_safe_app_id("org.mozilla.firefox"));
        assert!(is_safe_app_id("io.github.meridian_de.frame"));
        assert!(!is_safe_app_id("../etc"));
        assert!(!is_safe_app_id("foo/bar"));
        assert!(!is_safe_app_id("nodot"));
        assert!(!is_safe_app_id(""));
    }
}
