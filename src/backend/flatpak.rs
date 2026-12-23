use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use libappstream::{
    gio::{self, prelude::CancellableExt},
    glib,
};
use serde::{Deserialize, Serialize};

use crate::{
    backend::{
        flatpak_dl::{
            self, Installation, ProgressSnapshot, RefKind, Transaction, TransactionHooks,
        },
        local::{derive_remote_id, read_bounded_descriptor, validate_remote_name},
        permissions::parse_flatpak_permissions,
    },
    catalog::{
        FlatpakInstalledState,
        media::{MAX_DESCRIPTOR_BYTES, download_https_bounded, validate_media_url},
    },
    model::{
        ActiveJob, AppId, BackendAvailability, BackendError, FlatpakScope, IconSource, JobKind,
        JobPhase, LocalFileKind, LocalPackageInfo, OriginKey, PendingUpdate, PermissionItem,
        RepoKind, RepoSource, RuntimeEntry, UpdateSeverity,
    },
    tr,
};

const PROGRESS_INTERVAL_MS: u32 = 100;
const FLATPAK_ERROR_PERMISSION_DENIED: i32 = 22;
const FLATPAK_ERROR_AUTHENTICATION_FAILED: i32 = 23;
const FLATPAK_ERROR_NOT_AUTHORIZED: i32 = 24;

pub fn availability() -> BackendAvailability {
    flatpak_dl::availability()
}

pub fn is_available() -> bool {
    flatpak_dl::api().is_ok()
}

pub fn open_installation(scope: FlatpakScope) -> Result<Installation, BackendError> {
    let api = flatpak_dl::api().map_err(|err| BackendError::Unavailable(err.to_string()))?;
    let result = match scope {
        FlatpakScope::User => Installation::open_user(api),
        FlatpakScope::System => Installation::open_system(api),
    };
    result.map_err(|err| BackendError::Unavailable(format!("Flatpak {scope:?}: {err}")))
}

pub struct LocalFlatpakSnapshot {
    pub availability: BackendAvailability,
    pub installed: Vec<FlatpakInstalledState>,
    pub runtimes: Vec<RuntimeEntry>,
    pub repos: Vec<RepoSource>,
}

pub fn load_local_snapshot(include_unused: bool) -> LocalFlatpakSnapshot {
    let availability = availability();
    if !availability.is_available() {
        return LocalFlatpakSnapshot {
            availability,
            installed: Vec::new(),
            runtimes: Vec::new(),
            repos: Vec::new(),
        };
    }

    let mut installed = Vec::new();
    let mut runtimes = Vec::new();
    let mut repos = Vec::new();

    for scope in [FlatpakScope::User, FlatpakScope::System] {
        let Ok(inst) = open_installation(scope) else {
            continue;
        };
        let unused_refs: HashSet<String> = if include_unused {
            inst.list_unused_ref_names(None)
                .unwrap_or_default()
                .into_iter()
                .collect()
        } else {
            HashSet::new()
        };
        if let Ok(refs) = inst.list_installed_refs_light() {
            collect_installed_refs(scope, refs, &unused_refs, &mut installed, &mut runtimes);
        }
        if let Ok(found_remotes) = inst.list_remotes() {
            collect_remotes(scope, found_remotes, &mut repos);
        }
    }

    LocalFlatpakSnapshot {
        availability,
        installed,
        runtimes,
        repos,
    }
}

fn collect_installed_refs(
    scope: FlatpakScope,
    refs: Vec<flatpak_dl::InstalledRefInfo>,
    unused_refs: &HashSet<String>,
    apps: &mut Vec<FlatpakInstalledState>,
    runtimes: &mut Vec<RuntimeEntry>,
) {
    for item in refs {
        match item.kind {
            RefKind::App => {
                let permissions = item.metadata_ini.as_deref().map(parse_flatpak_permissions);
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

fn collect_remotes(
    scope: FlatpakScope,
    remotes: Vec<flatpak_dl::RemoteInfo>,
    repos: &mut Vec<RepoSource>,
) {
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

pub fn list_unused_ref_keys() -> HashSet<(FlatpakScope, String)> {
    if !is_available() {
        return HashSet::new();
    }
    let mut keys = HashSet::new();
    for scope in [FlatpakScope::User, FlatpakScope::System] {
        let Ok(inst) = open_installation(scope) else {
            continue;
        };
        for ref_name in inst.list_unused_ref_names(None).unwrap_or_default() {
            if let Some((_, name, _, branch)) = parse_flatpak_ref_parts(&ref_name) {
                keys.insert((scope, format!("{name}/{}", branch.unwrap_or_default())));
            }
        }
    }
    keys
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
        if let Ok(remotes) = inst.list_remotes() {
            collect_remotes(scope, remotes, &mut repos);
        }
    }
    repos
}

pub fn list_updates(refresh_remote: bool) -> (Vec<PendingUpdate>, Option<BackendError>) {
    if !is_available() {
        return (Vec::new(), None);
    }
    let mut updates = Vec::new();
    let mut first_error = None;
    for scope in [FlatpakScope::User, FlatpakScope::System] {
        let Ok(inst) = open_installation(scope) else {
            continue;
        };
        if refresh_remote {
            refresh_installation_appstream(&inst);
        }
        let refs = match inst.list_refs_for_update() {
            Ok(refs) => refs,
            Err(error) => {
                tracing::warn!("Flatpak update check failed ({scope:?}): {error}");
                if first_error.is_none() {
                    first_error = Some(BackendError::Failed(error.to_string()));
                }
                continue;
            }
        };
        for item in refs {
            let download_size = (refresh_remote && !item.origin.is_empty())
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
            updates.push(pending_update_from_ref(scope, item, download_size));
        }
    }
    (updates, first_error)
}

fn pending_update_from_ref(
    scope: FlatpakScope,
    item: flatpak_dl::UpdateRefInfo,
    download_size: Option<u64>,
) -> PendingUpdate {
    let is_runtime = item.kind == RefKind::Runtime;
    let name = item
        .appdata_name
        .filter(|val| !val.is_empty())
        .unwrap_or_else(|| item.name.clone());
    let new_version = item.branch;
    let origin = OriginKey::Flatpak {
        scope,
        remote: item.origin,
        ref_name: item.ref_name,
    };
    PendingUpdate {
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
        latest_commit: item.latest_commit.filter(|val| !val.is_empty()),
        download_size,
        severity: UpdateSeverity::Normal,
        changelog: None,
        requires_restart: false,
        is_runtime,
    }
}

pub fn fetch_permissions(
    scope: FlatpakScope,
    remote: &str,
    ref_name: &str,
    installed: bool,
) -> Option<Vec<PermissionItem>> {
    if !is_available() {
        return None;
    }
    let inst = open_installation(scope).ok()?;
    if installed && let Some(metadata) = inst.load_installed_metadata_for_ref(ref_name) {
        return Some(parse_flatpak_permissions(&metadata));
    }
    let (kind, name, arch, branch) = parse_flatpak_ref_parts(ref_name)?;
    let metadata = inst.fetch_remote_metadata(remote, kind, name, arch, branch)?;
    Some(parse_flatpak_permissions(&metadata))
}

fn parse_flatpak_ref_parts(ref_name: &str) -> Option<(RefKind, &str, Option<&str>, Option<&str>)> {
    let mut parts = ref_name.split('/');
    let kind = match parts.next()? {
        "app" => RefKind::App,
        "runtime" => RefKind::Runtime,
        _ => return None,
    };
    let name = parts.next().filter(|s| !s.is_empty())?;
    let arch = parts.next().filter(|s| !s.is_empty());
    let branch = parts.next().filter(|s| !s.is_empty());
    Some((kind, name, arch, branch))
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionSpec {
    pub job_id: u64,
    pub target_key: String,
    pub title: String,
    pub kind: JobKind,
    pub scope: FlatpakScope,
    pub action: FlatpakAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    if cancellable.is_cancelled() {
        return Err(BackendError::Canceled);
    }
    if let FlatpakAction::InstallLocal(ref info) = spec.action
        && info.kind == LocalFileKind::FlatpakRepo
    {
        let remote_id = match info.id.as_deref() {
            Some(id) => validate_remote_name(id)?,
            None => derive_remote_id(&info.path, &info.name)?,
        };
        return add_remote_from_file(spec.scope, &info.path, &remote_id, &info.name);
    }

    let inst = open_installation(spec.scope)?;
    let tx = Transaction::for_installation(&inst, Some(cancellable))
        .map_err(|err| map_glib_error(&err))?;
    tx.add_default_dependency_sources();

    let delete_data_app = populate_transaction(&inst, &tx, &spec.action, cancellable)?;
    if cancellable.is_cancelled() {
        return Err(BackendError::Canceled);
    }
    if tx.is_empty() {
        return Ok(tr!("toast-already-up-to-date", name = spec.title.as_str()));
    }

    let continue_on_error =
        matches!(spec.action, FlatpakAction::UpdateRefs(ref refs) if refs.len() > 1);
    let op_errors = Arc::new(Mutex::new(Vec::<String>::new()));
    wire_transaction_signals(
        &tx,
        spec,
        cancellable,
        continue_on_error,
        Arc::clone(&op_errors),
        on_progress,
    );

    tx.run(Some(cancellable))
        .map_err(|err| map_glib_error(&err))?;

    let failures = op_errors
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default();
    if !failures.is_empty() {
        return Err(BackendError::Failed(tr!(
            "error-partial-update-failed",
            count = failures.len() as u64,
            detail = failures.join("; ")
        )));
    }

    if let Some(app_id) = delete_data_app
        && let Err(error) = delete_app_data_dir(&app_id)
    {
        tracing::warn!("failed to remove app data for {app_id}: {error}");
    }

    Ok(match spec.kind {
        JobKind::Install | JobKind::InstallLocal => {
            tr!("toast-installed", name = spec.title.as_str())
        }
        JobKind::Remove => tr!("toast-uninstalled", name = spec.title.as_str()),
        JobKind::RemoveUnused => tr!("toast-unused-removed"),
        _ => tr!("toast-updated", name = spec.title.as_str()),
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
                if let Err(error) = tx.add_uninstall(&ref_name) {
                    tracing::warn!(
                        "could not queue unused runtime {ref_name} for removal: {error}"
                    );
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
    cancellable: &gio::Cancellable,
    continue_on_error: bool,
    op_errors: Arc<Mutex<Vec<String>>>,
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
    let cancel_for_prog = cancellable.clone();
    let job_id = spec.job_id;
    let target_key = spec.target_key.clone();
    let title = spec.title.clone();
    let kind = spec.kind;
    let on_snapshot = Arc::new(move |snap: ProgressSnapshot| {
        if cancel_for_prog.is_cancelled() {
            return;
        }
        let step_count = total_for_prog.load(Ordering::Relaxed).max(1) as f32;
        let finished = done_for_prog.load(Ordering::Relaxed) as f32;
        let op_frac = (snap.progress.clamp(0, 100) as f32) / 100.0;
        let overall = ((finished + op_frac) / step_count).clamp(0.0, 1.0);
        let status_text = snap.status.unwrap_or_else(|| title.clone());
        let phase = if snap.estimating || snap.progress < 100 {
            JobPhase::Downloading
        } else {
            JobPhase::Applying
        };
        progress_cb(ActiveJob {
            id: job_id,
            target_key: target_key.clone(),
            title: title.clone(),
            kind,
            phase,
            progress: Some(overall),
            status_text,
            allow_cancel: true,
        });
    });

    let done_for_finish = Arc::clone(&completed_ops);
    let on_operation_done = Arc::new(move || {
        done_for_finish.fetch_add(1, Ordering::Relaxed);
    });

    let on_operation_error = Arc::new(move |message: String| {
        if let Ok(mut guard) = op_errors.lock() {
            guard.push(message);
        }
    });

    tx.connect_signals(TransactionHooks {
        update_interval_ms: PROGRESS_INTERVAL_MS,
        on_ready,
        on_progress: on_snapshot,
        on_operation_done,
        on_operation_error,
        continue_on_error,
    });
}

pub fn toggle_remote(scope: FlatpakScope, name: &str, enabled: bool) -> Result<(), BackendError> {
    let inst = open_installation(scope)?;
    inst.toggle_remote(name, enabled)
        .map_err(|err| map_glib_error(&err))
}

pub fn add_remote(scope: FlatpakScope, name: &str, url: &str) -> Result<(), BackendError> {
    let valid_name = validate_remote_name(name)?;
    let validated =
        validate_media_url(url).map_err(|err| BackendError::InvalidInput(err.to_string()))?;
    let inst = open_installation(scope)?;
    let is_repo_file = Path::new(validated.path())
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("flatpakrepo"));
    if is_repo_file {
        let bytes = download_https_bounded(validated.as_str(), MAX_DESCRIPTOR_BYTES)
            .map_err(|err| BackendError::Network(err.to_string()))?;
        inst.add_remote_bytes(&valid_name, bytes)
            .map_err(|err| map_glib_error(&err))
    } else {
        inst.add_remote_url(&valid_name, validated.as_str())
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
    remote_id: &str,
    display_name: &str,
) -> Result<String, BackendError> {
    let bytes = read_bounded_descriptor(path)?;
    let inst = open_installation(scope)?;
    inst.add_remote_bytes(remote_id, bytes)
        .map_err(|err| map_glib_error(&err))?;
    Ok(tr!("toast-remote-added", name = display_name))
}

fn delete_app_data_dir(app_id: &str) -> io::Result<()> {
    if !is_safe_app_id(app_id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("refusing to delete invalid app ID {app_id}"),
        ));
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
    let mut segments = app_id.split('.');
    let mut count = 0_usize;
    for segment in &mut segments {
        let Some(first) = segment.chars().next() else {
            return false;
        };
        if !(first.is_ascii_alphabetic() || first == '_') {
            return false;
        }
        if !segment
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        {
            return false;
        }
        count += 1;
    }
    count >= 2
}

fn map_glib_error(error: &glib::Error) -> BackendError {
    if error.matches(gio::IOErrorEnum::Cancelled) {
        return BackendError::Canceled;
    }
    if error.matches(gio::IOErrorEnum::PermissionDenied) {
        return BackendError::AuthorizationDenied;
    }
    if let Ok(api) = flatpak_dl::api()
        && error.domain() == api.error_quark()
        && matches!(
            error.code(),
            FLATPAK_ERROR_PERMISSION_DENIED
                | FLATPAK_ERROR_AUTHENTICATION_FAILED
                | FLATPAK_ERROR_NOT_AUTHORIZED
        )
    {
        return BackendError::AuthorizationDenied;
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
        assert!(is_safe_app_id("org.hexmoss.Frame"));
        assert!(!is_safe_app_id("../etc"));
        assert!(!is_safe_app_id("foo/bar"));
        assert!(!is_safe_app_id("nodot"));
        assert!(!is_safe_app_id(".hidden.app"));
        assert!(!is_safe_app_id("org.example."));
        assert!(!is_safe_app_id("org..example"));
        assert!(!is_safe_app_id(""));
        assert!(delete_app_data_dir("../etc").is_err());
    }

    #[test]
    fn parses_flatpak_ref_parts_correctly() {
        let parsed = parse_flatpak_ref_parts("app/org.blender.Blender/x86_64/stable")
            .expect("valid app ref");
        assert_eq!(
            parsed,
            (
                RefKind::App,
                "org.blender.Blender",
                Some("x86_64"),
                Some("stable")
            )
        );
        assert!(parse_flatpak_ref_parts("invalid/ref").is_none());
    }

    #[test]
    fn preserves_latest_commit_on_flatpak_pending_update() {
        let info = flatpak_dl::UpdateRefInfo {
            ref_name: "app/org.mozilla.firefox/aarch64/stable".to_owned(),
            name: "org.mozilla.firefox".to_owned(),
            arch: Some("aarch64".to_owned()),
            branch: "stable".to_owned(),
            origin: "flathub".to_owned(),
            kind: RefKind::App,
            appdata_name: Some("Firefox".to_owned()),
            appdata_summary: Some("Web Browser".to_owned()),
            appdata_version: Some("134.0".to_owned()),
            latest_commit: Some("abcdef1234567890".to_owned()),
        };
        let update = pending_update_from_ref(FlatpakScope::System, info, Some(1024));
        assert_eq!(update.new_version, "stable");
        assert_eq!(update.latest_commit.as_deref(), Some("abcdef1234567890"));

        let empty_commit_info = flatpak_dl::UpdateRefInfo {
            ref_name: "app/org.mozilla.firefox/aarch64/stable".to_owned(),
            name: "org.mozilla.firefox".to_owned(),
            arch: Some("aarch64".to_owned()),
            branch: "stable".to_owned(),
            origin: "flathub".to_owned(),
            kind: RefKind::App,
            appdata_name: None,
            appdata_summary: None,
            appdata_version: None,
            latest_commit: Some(String::new()),
        };
        let empty = pending_update_from_ref(FlatpakScope::User, empty_commit_info, None);
        assert_eq!(empty.latest_commit, None);
    }
}
