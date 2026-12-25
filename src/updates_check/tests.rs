use super::*;
use crate::model::{FlatpakScope, IconSource, OriginKey, UpdateSeverity};

fn sample_update(name: &str, ver: &str) -> PendingUpdate {
    PendingUpdate {
        id: name.to_owned(),
        app_id: None,
        origin: OriginKey::Flatpak {
            scope: FlatpakScope::User,
            remote: "flathub".to_owned(),
            ref_name: format!("app/{name}/x86_64/stable"),
        },
        name: name.to_owned(),
        summary: String::new(),
        icon: IconSource::Fallback,
        old_version: None,
        new_version: ver.to_owned(),
        latest_commit: None,
        download_size: None,
        severity: UpdateSeverity::Normal,
        changelog: None,
        requires_restart: false,
        is_runtime: false,
    }
}

#[test]
fn deduplicates_unchanged_update_sets_and_persists_state() {
    let first = fingerprint_updates(&[
        sample_update("org.b.App", "2.0"),
        sample_update("org.a.App", "1.0"),
    ]);
    let same_reordered = fingerprint_updates(&[
        sample_update("org.a.App", "1.0"),
        sample_update("org.b.App", "2.0"),
    ]);
    let newer = fingerprint_updates(&[
        sample_update("org.a.App", "1.1"),
        sample_update("org.b.App", "2.0"),
    ]);
    assert!(!should_notify(&first, &same_reordered));
    assert!(should_notify(&first, &newer));
    assert!(!should_notify(&first, &[]));

    let dir = tempfile::tempdir().expect("tempdir");
    let file = dir.path().join("last-notified.toml");
    write_last_notified(
        &file,
        &LastNotified {
            items: first.clone(),
        },
    )
    .expect("write last notified");
    assert_eq!(read_last_notified(&file).items, first);
}

#[test]
fn returns_failure_exit_code_when_check_or_notify_fails() {
    assert_eq!(
        run_with_check(async { Err(UpdateCheckError::Notify("bus unavailable".to_owned())) }),
        ExitCode::FAILURE
    );
    assert_eq!(
        run_with_check(async { Err(UpdateCheckError::Check("remote unreachable".to_owned())) }),
        ExitCode::FAILURE
    );
    assert_eq!(run_with_check(async { Ok(()) }), ExitCode::SUCCESS);
}

#[test]
fn check_failure_with_empty_updates_preserves_last_notified_state() {
    let prev = vec!["flatpak:user:flathub:app/org.a.App/x86_64/stable=abc".to_owned()];
    assert_eq!(
        decide_notification_step(&prev, &[], true),
        NotificationStep::Skip
    );
    assert_eq!(
        decide_notification_step(&prev, &[], false),
        NotificationStep::ClearState
    );
    let next = vec!["flatpak:user:flathub:app/org.a.App/x86_64/stable=def".to_owned()];
    assert_eq!(
        decide_notification_step(&prev, &next, true),
        NotificationStep::Send
    );
}

#[test]
fn updates_notification_sets_app_icon_and_show_updates_action() {
    let regular = sample_update("org.a.App", "1.0");
    let note = build_updates_notification(std::slice::from_ref(&regular));
    assert_eq!(note.icon.as_deref(), Some(APP_ID));
    assert_eq!(note.default_action.as_deref(), Some("show-updates"));
    assert_eq!(note.buttons.len(), 1);
    assert_eq!(note.buttons[0].action, "show-updates");
    assert_eq!(note.priority, Priority::Normal);

    let mut security = regular;
    security.severity = UpdateSeverity::Security;
    let urgent = build_updates_notification(&[security]);
    assert_eq!(urgent.priority, Priority::High);
}

#[test]
fn flatpak_new_commit_on_same_branch_changes_fingerprint_and_renotifies() {
    let mut first_build = sample_update("org.mozilla.firefox", "stable");
    first_build.latest_commit = Some("1111aaaa".to_owned());

    let mut second_build = sample_update("org.mozilla.firefox", "stable");
    second_build.latest_commit = Some("2222bbbb".to_owned());

    let first = fingerprint_updates(std::slice::from_ref(&first_build));
    let same = fingerprint_updates(std::slice::from_ref(&first_build));
    let second = fingerprint_updates(std::slice::from_ref(&second_build));

    assert!(!should_notify(&first, &same));
    assert_ne!(first, second);
    assert!(should_notify(&first, &second));

    let mut empty_commit = sample_update("org.mozilla.firefox", "stable");
    empty_commit.latest_commit = Some(String::new());
    assert_eq!(
        fingerprint_updates(&[empty_commit]),
        vec!["flatpak:user:flathub:app/org.mozilla.firefox/x86_64/stable=stable"]
    );
}

#[test]
fn read_last_notified_rejects_fifo_and_oversized_files() {
    let from_fifo = crate::state_file::tests::run_on_fifo("last-notified.fifo", |path| {
        read_last_notified(&path)
    });
    assert_eq!(from_fifo, LastNotified::default());

    let dir = tempfile::tempdir().expect("tempdir");
    let oversized = dir.path().join("last-notified.toml");
    let limit = usize::try_from(crate::state_file::MAX_SYS_READ_BYTES).expect("64 KiB fits");
    let content = format!("items = [\"app=1.0\"]\n# {}\n", "x".repeat(limit));
    fs::write(&oversized, content).expect("write oversized last-notified");
    assert_eq!(
        read_last_notified(&oversized),
        LastNotified::default(),
        "oversized last-notified state must be ignored"
    );
}
