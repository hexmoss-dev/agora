use super::*;
use crate::settings::CheckInterval;

#[test]
fn writes_systemd_timer_dropin_for_interval() {
    let dir = tempfile::tempdir().expect("tempdir");
    let dropin = dir.path().join("override.conf");
    let prefs = AgoraPreferences {
        check_interval: CheckInterval::SixHours,
        ..AgoraPreferences::default()
    };
    write_timer_override(dir.path(), &dropin, &prefs).expect("write timer override");
    let written = fs::read_to_string(&dropin).expect("read override");
    assert!(written.contains("OnUnitActiveSec=6h"));
    assert!(!is_nm_state_online(50));
    assert!(is_nm_state_online(60));
    assert!(is_nm_state_online(70));
}

#[test]
fn startup_timer_reconcile_enables_fresh_install_and_respects_manual_disable_or_mask() {
    let default_prefs = AgoraPreferences::default();
    let default_override = render_timer_override(&default_prefs);

    assert_eq!(
        plan_startup_timer_reconcile(&default_prefs, "disabled", "inactive", None),
        TimerReconcileAction::EnableAndStart {
            write_override: true
        }
    );
    assert_eq!(
        plan_startup_timer_reconcile(
            &default_prefs,
            "disabled",
            "inactive",
            Some(&default_override),
        ),
        TimerReconcileAction::None
    );
    assert_eq!(
        plan_startup_timer_reconcile(&default_prefs, "masked", "inactive", None),
        TimerReconcileAction::None
    );
    assert_eq!(
        plan_startup_timer_reconcile(&default_prefs, "masked-runtime", "inactive", None),
        TimerReconcileAction::None
    );
    assert_eq!(
        plan_startup_timer_reconcile(&default_prefs, "enabled", "inactive", None),
        TimerReconcileAction::Start {
            write_override: true
        }
    );
    assert_eq!(
        plan_startup_timer_reconcile(&default_prefs, "enabled", "active", Some(&default_override),),
        TimerReconcileAction::None
    );
    let weekly = AgoraPreferences {
        check_interval: CheckInterval::Weekly,
        ..AgoraPreferences::default()
    };
    assert_eq!(
        plan_startup_timer_reconcile(&weekly, "enabled", "active", Some(&default_override)),
        TimerReconcileAction::SyncOverride
    );
    let disabled_prefs = AgoraPreferences {
        auto_check_updates: false,
        ..AgoraPreferences::default()
    };
    assert_eq!(
        plan_startup_timer_reconcile(
            &disabled_prefs,
            "enabled",
            "active",
            Some(&default_override),
        ),
        TimerReconcileAction::DisableAndStop
    );
    assert_eq!(
        plan_startup_timer_reconcile(
            &disabled_prefs,
            "disabled",
            "inactive",
            Some(&default_override),
        ),
        TimerReconcileAction::None
    );
}

#[test]
fn timer_override_read_reads_valid_dropin_and_rejects_fifo_or_oversized() {
    let dir = tempfile::tempdir().expect("tempdir");
    let dropin = dir.path().join("override.conf");
    let prefs = AgoraPreferences::default();
    write_timer_override(dir.path(), &dropin, &prefs).expect("write timer override");
    assert_eq!(
        read_timer_override(&dropin),
        Some(render_timer_override(&prefs))
    );

    let from_fifo =
        crate::state_file::tests::run_on_fifo("override.fifo", |path| read_timer_override(&path));
    assert!(from_fifo.is_none());

    let oversized = dir.path().join("oversized.conf");
    let limit = usize::try_from(crate::state_file::MAX_SYS_READ_BYTES).expect("64 KiB fits");
    let content = format!("{}# {}\n", render_timer_override(&prefs), "x".repeat(limit));
    fs::write(&oversized, content).expect("write oversized override");
    assert!(
        read_timer_override(&oversized).is_none(),
        "oversized timer override must be ignored"
    );
}
