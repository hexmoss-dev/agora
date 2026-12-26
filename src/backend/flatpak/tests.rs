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
    let parsed =
        parse_flatpak_ref_parts("app/org.blender.Blender/x86_64/stable").expect("valid app ref");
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

#[test]
fn remove_dir_all_writable_cleans_readonly_subdirs_without_following_symlinks() {
    use std::os::unix::fs::PermissionsExt as _;

    let root = tempfile::tempdir().expect("tempdir");
    let external = root.path().join("external");
    fs::create_dir_all(&external).expect("create external");
    fs::write(external.join("keep.txt"), b"stay").expect("write keep");

    let app_dir = root.path().join("org.example.App");
    let nested = app_dir.join("cache/readonly");
    fs::create_dir_all(&nested).expect("create nested");
    fs::write(nested.join("entry.dat"), b"data").expect("write entry");
    std::os::unix::fs::symlink(&external, app_dir.join("link-out")).expect("symlink");
    fs::set_permissions(&nested, fs::Permissions::from_mode(0o555)).expect("chmod nested");
    fs::set_permissions(app_dir.join("cache"), fs::Permissions::from_mode(0o555))
        .expect("chmod cache");

    remove_dir_all_writable(&app_dir).expect("remove readonly tree");
    assert!(!app_dir.exists());
    assert!(
        external.join("keep.txt").exists(),
        "symlink target outside app data must stay untouched"
    );
}
