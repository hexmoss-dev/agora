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

use libflatpak::{Installation, RefKind, Remote, Transaction, gio, glib, prelude::*};

use crate::{
    backend::permissions::parse_flatpak_permissions,
    catalog::{
        FlatpakInstalledState,
        media::{MAX_DESCRIPTOR_BYTES, download_https_bounded, validate_media_url},
    },
    model::{
        ActiveJob, AppId, BackendError, FlatpakScope, IconSource, JobKind, JobPhase, LocalFileKind,
        LocalPackageInfo, OriginKey, PendingUpdate, RepoKind, RepoSource, RuntimeEntry,
        UpdateSeverity,
    },
};

const PROGRESS_INTERVAL_MS: u32 = 100;

pub fn open_installation(scope: FlatpakScope) -> Result<Installation, BackendError> {
    let result = match scope {
        FlatpakScope::User => Installation::new_user(gio::Cancellable::NONE),
        FlatpakScope::System => Installation::new_system(gio::Cancellable::NONE),
    };
    result.map_err(|err| BackendError::Unavailable(format!("Flatpak {scope:?}: {err}")))
}

pub fn list_installed() -> (Vec<FlatpakInstalledState>, Vec<RuntimeEntry>) {
    let mut apps = Vec::new();
    let mut runtimes = Vec::new();

    for scope in [FlatpakScope::User, FlatpakScope::System] {
        let Ok(inst) = open_installation(scope) else {
            continue;
        };
        let unused_refs: HashSet<String> = inst
            .list_unused_refs(None, gio::Cancellable::NONE)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|item| item.format_ref().map(|r| r.to_string()))
            .collect();

        let Ok(refs) = inst.list_installed_refs(gio::Cancellable::NONE) else {
            continue;
        };
        for item in refs {
            let Some(ref_name) = item.format_ref().map(|r| r.to_string()) else {
                continue;
            };
            let id_str = item.name().map(|val| val.to_string()).unwrap_or_default();
            let branch = item.branch().map(|val| val.to_string()).unwrap_or_default();
            let remote = item.origin().map(|val| val.to_string()).unwrap_or_default();
            let version = item
                .appdata_version()
                .map(|val| val.to_string())
                .filter(|val| !val.is_empty());
            let installed_size = item.installed_size();

            match item.kind() {
                RefKind::App => {
                    let permissions = item
                        .load_metadata(gio::Cancellable::NONE)
                        .ok()
                        .and_then(|bytes| String::from_utf8(bytes.to_vec()).ok())
                        .map(|ini| parse_flatpak_permissions(&ini))
                        .unwrap_or_default();
                    let name = item
                        .appdata_name()
                        .map(|val| val.to_string())
                        .filter(|val| !val.is_empty())
                        .unwrap_or_else(|| id_str.clone());
                    let summary = item
                        .appdata_summary()
                        .map(|val| val.to_string())
                        .unwrap_or_default();
                    apps.push(FlatpakInstalledState {
                        app_id: AppId::normalized(&id_str),
                        name,
                        summary,
                        scope,
                        remote,
                        ref_name,
                        branch,
                        version,
                        installed_size,
                        eol: item.eol().map(|val| val.to_string()),
                        permissions,
                    });
                }
                RefKind::Runtime => {
                    let name = item
                        .appdata_name()
                        .map(|val| val.to_string())
                        .filter(|val| !val.is_empty())
                        .unwrap_or_else(|| id_str.clone());
                    let is_addon = id_str.contains(".Locale")
                        || id_str.contains(".GL.")
                        || id_str.contains(".Extension.")
                        || id_str.contains(".Theme.");
                    let unused = unused_refs.contains(&ref_name);
                    runtimes.push(RuntimeEntry {
                        id: id_str,
                        name,
                        version: version.unwrap_or_else(|| branch.clone()),
                        branch,
                        remote,
                        scope,
                        installed_size,
                        is_addon,
                        unused,
                    });
                }
                _ => {}
            }
        }
    }

    (apps, runtimes)
}

pub fn list_remotes() -> Vec<RepoSource> {
    let mut repos = Vec::new();
    for scope in [FlatpakScope::User, FlatpakScope::System] {
        let Ok(inst) = open_installation(scope) else {
            continue;
        };
        let Ok(remotes) = inst.list_remotes(gio::Cancellable::NONE) else {
            continue;
        };
        for remote in remotes {
            let Some(id) = remote.name().map(|val| val.to_string()) else {
                continue;
            };
            let title = remote
                .title()
                .map(|val| val.to_string())
                .filter(|val| !val.is_empty())
                .unwrap_or_else(|| id.clone());
            repos.push(RepoSource {
                id,
                title,
                url: remote.url().map(|val| val.to_string()),
                description: remote
                    .comment()
                    .or_else(|| remote.description())
                    .map(|val| val.to_string()),
                enabled: !remote.is_disabled(),
                kind: RepoKind::Flatpak(scope),
            });
        }
    }
    repos
}

pub fn list_updates(refresh_appstream: bool) -> Vec<PendingUpdate> {
    let mut updates = Vec::new();
    for scope in [FlatpakScope::User, FlatpakScope::System] {
        let Ok(inst) = open_installation(scope) else {
            continue;
        };
        if refresh_appstream {
            refresh_installation_appstream(&inst);
        }
        let Ok(refs) = inst.list_installed_refs_for_update(gio::Cancellable::NONE) else {
            continue;
        };
        for item in refs {
            let Some(ref_name) = item.format_ref().map(|r| r.to_string()) else {
                continue;
            };
            let id_str = item.name().map(|val| val.to_string()).unwrap_or_default();
            let remote = item.origin().map(|val| val.to_string()).unwrap_or_default();
            let branch = item.branch().map(|val| val.to_string()).unwrap_or_default();
            let arch = item.arch().map(|val| val.to_string());
            let old_version = item
                .appdata_version()
                .map(|val| val.to_string())
                .filter(|val| !val.is_empty());
            let download_size = if remote.is_empty() {
                None
            } else {
                inst.fetch_remote_ref_sync(
                    &remote,
                    item.kind(),
                    &id_str,
                    arch.as_deref(),
                    Some(&branch),
                    gio::Cancellable::NONE,
                )
                .ok()
                .map(|remote_ref| remote_ref.download_size())
            };
            let is_runtime = item.kind() == RefKind::Runtime;
            let name = item
                .appdata_name()
                .map(|val| val.to_string())
                .filter(|val| !val.is_empty())
                .unwrap_or_else(|| id_str.clone());
            let summary = item
                .appdata_summary()
                .map(|val| val.to_string())
                .unwrap_or_default();
            let new_version = item
                .latest_commit()
                .map_or_else(|| branch.clone(), |commit| commit.chars().take(8).collect());

            let origin = OriginKey::Flatpak {
                scope,
                remote,
                ref_name: ref_name.clone(),
            };
            updates.push(PendingUpdate {
                id: origin.stable_id(),
                app_id: (!is_runtime).then(|| AppId::normalized(&id_str)),
                origin,
                name,
                summary,
                icon: if is_runtime {
                    IconSource::Fallback
                } else {
                    IconSource::Themed(id_str)
                },
                old_version,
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
    let Ok(remotes) = inst.list_remotes(gio::Cancellable::NONE) else {
        return;
    };
    for remote in remotes {
        if remote.is_disabled() {
            continue;
        }
        let Some(name) = remote.name() else {
            continue;
        };
        if let Err(error) =
            inst.update_appstream_full_sync(name.as_str(), None, None, gio::Cancellable::NONE)
        {
            tracing::debug!("flatpak appstream update failed for {name}: {error}");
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
            tx.add_install(remote, ref_name, &[])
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
                tx.add_update(ref_name, &[], None)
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
                .list_unused_refs(None, Some(cancellable))
                .map_err(|err| map_glib_error(&err))?;
            for item in unused {
                if let Some(ref_name) = item.format_ref() {
                    let _ = tx.add_uninstall(ref_name.as_str());
                }
            }
            Ok(None)
        }
    }
}

fn add_local_install_op(tx: &Transaction, info: &LocalPackageInfo) -> Result<(), BackendError> {
    match info.kind {
        LocalFileKind::FlatpakRef => {
            let raw = read_bounded_descriptor(&info.path)?;
            let bytes = glib::Bytes::from_owned(raw);
            tx.add_install_flatpakref(&bytes)
                .map_err(|err| map_glib_error(&err))
        }
        LocalFileKind::FlatpakBundle => {
            let file = gio::File::for_path(&info.path);
            tx.add_install_bundle(&file, None)
                .map_err(|err| map_glib_error(&err))
        }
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
    tx.connect_ready(move |transaction| {
        let count = transaction.operations().len().max(1);
        total_for_ready.store(count, Ordering::Relaxed);
        true
    });

    let cb_for_op = Arc::clone(&progress_cb);
    let total_for_op = Arc::clone(&total_ops);
    let done_for_op = Arc::clone(&completed_ops);
    let job_id = spec.job_id;
    let target_key = spec.target_key.clone();
    let title = spec.title.clone();
    let kind = spec.kind;

    tx.connect_new_operation(move |_tx, _op, progress| {
        progress.set_update_frequency(PROGRESS_INTERVAL_MS);
        let cb = Arc::clone(&cb_for_op);
        let total = Arc::clone(&total_for_op);
        let done = Arc::clone(&done_for_op);
        let target_key = target_key.clone();
        let title = title.clone();
        progress.connect_changed(move |prog| {
            let step_count = total.load(Ordering::Relaxed).max(1) as f32;
            let finished = done.load(Ordering::Relaxed) as f32;
            let op_frac = (prog.progress().clamp(0, 100) as f32) / 100.0;
            let overall = ((finished + op_frac) / step_count).clamp(0.0, 1.0);
            let status_text = prog
                .status()
                .map_or_else(|| title.clone(), |val| val.to_string());
            cb(ActiveJob {
                id: job_id,
                target_key: target_key.clone(),
                title: title.clone(),
                kind,
                phase: if prog.is_estimating() {
                    JobPhase::Downloading
                } else {
                    JobPhase::Applying
                },
                progress: Some(overall),
                status_text,
                allow_cancel: true,
            });
        });
    });

    let done_for_finish = Arc::clone(&completed_ops);
    tx.connect_operation_done(move |_tx, _op, _commit, _result| {
        done_for_finish.fetch_add(1, Ordering::Relaxed);
    });

    tx.connect_operation_error(move |_tx, _op, error, _details| {
        tracing::warn!("flatpak transaction operation error: {error}");
        continue_on_error
    });
}

pub fn toggle_remote(scope: FlatpakScope, name: &str, enabled: bool) -> Result<(), BackendError> {
    let inst = open_installation(scope)?;
    let remote = inst
        .remote_by_name(name, gio::Cancellable::NONE)
        .map_err(|err| map_glib_error(&err))?;
    remote.set_disabled(!enabled);
    inst.modify_remote(&remote, gio::Cancellable::NONE)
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
    let remote = if is_repo_file {
        let bytes = download_https_bounded(validated.as_str(), MAX_DESCRIPTOR_BYTES)
            .map_err(|err| BackendError::Network(err.to_string()))?;
        Remote::from_file(trimmed_name, &glib::Bytes::from_owned(bytes))
            .map_err(|err| map_glib_error(&err))?
    } else {
        let remote = Remote::new(trimmed_name);
        remote.set_url(validated.as_str());
        remote.set_title(trimmed_name);
        remote
    };
    inst.add_remote(&remote, true, gio::Cancellable::NONE)
        .map_err(|err| map_glib_error(&err))
}

pub fn remove_remote(scope: FlatpakScope, name: &str) -> Result<(), BackendError> {
    let inst = open_installation(scope)?;
    inst.remove_remote(name, gio::Cancellable::NONE)
        .map_err(|err| map_glib_error(&err))
}

fn add_remote_from_file(
    scope: FlatpakScope,
    path: &Path,
    name: &str,
) -> Result<String, BackendError> {
    let bytes = read_bounded_descriptor(path)?;
    let remote = Remote::from_file(name, &glib::Bytes::from_owned(bytes))
        .map_err(|err| map_glib_error(&err))?;
    let inst = open_installation(scope)?;
    inst.add_remote(&remote, true, gio::Cancellable::NONE)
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
