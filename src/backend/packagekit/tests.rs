use super::offline::{OfflineAckState, read_offline_ack, write_offline_ack};
use super::transaction::{
    EXIT_CANCELLED_PRIORITY, EXIT_SUCCESS, TxOutcome, collect_tx_signals, finalize_tx_outcome,
    map_pk_status_phase,
};
use super::*;
use crate::model::JobPhase;

#[test]
fn parses_packagekit_package_ids() {
    let installed =
        parse_package_id("ripgrep;14.1.1-1.fc45;x86_64;installed:fedora").expect("installed id");
    assert_eq!(installed.name, "ripgrep");
    assert_eq!(installed.version, "14.1.1-1.fc45");
    assert_eq!(installed.arch, "x86_64");
    assert_eq!(installed.repo, "fedora");
    assert!(installed.installed_hint);

    let available = parse_package_id("blender;4.3.1-2.fc45;x86_64;updates").expect("available id");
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

#[test]
fn read_offline_ack_rejects_fifo_and_oversized_files() {
    let from_fifo = crate::state_file::tests::run_on_fifo("offline-result.fifo", |path| {
        read_offline_ack(&path)
    });
    assert_eq!(from_fifo, OfflineAckState::default());

    let dir = tempfile::tempdir().expect("tempdir");
    let oversized = dir.path().join("offline-result.toml");
    let limit = usize::try_from(crate::state_file::MAX_SYS_READ_BYTES).expect("64 KiB fits");
    let content = format!(
        "acknowledged = \"Success=true;\"\n# {}\n",
        "x".repeat(limit)
    );
    std::fs::write(&oversized, content).expect("write oversized ack");
    assert_eq!(
        read_offline_ack(&oversized),
        OfflineAckState::default(),
        "oversized offline ack must be ignored"
    );
}

#[test]
fn collect_tx_signals_aborts_when_packagekit_owner_vanishes_or_changes() {
    use futures_util::{FutureExt, stream};

    let vanished = collect_tx_signals(
        stream::pending(),
        stream::pending(),
        stream::iter([None]),
        ":1.old",
        None,
    )
    .now_or_never();
    assert!(
        matches!(vanished, Some(Err(BackendError::Unavailable(_)))),
        "owner loss must abort immediately with Unavailable, got {:?}",
        vanished.as_ref().map(|res| res.as_ref().err())
    );

    let replaced = collect_tx_signals(
        stream::pending(),
        stream::pending(),
        stream::iter([Some(":1.restarted".to_owned())]),
        ":1.old",
        None,
    )
    .now_or_never();
    assert!(
        matches!(replaced, Some(Err(BackendError::Unavailable(_)))),
        "owner change must abort immediately with Unavailable, got {:?}",
        replaced.as_ref().map(|res| res.as_ref().err())
    );

    let ended = collect_tx_signals(
        stream::pending(),
        stream::pending(),
        stream::empty(),
        ":1.old",
        None,
    )
    .now_or_never();
    assert!(
        matches!(ended, Some(Err(BackendError::Unavailable(_)))),
        "ended owner stream must abort immediately with Unavailable, got {:?}",
        ended.as_ref().map(|res| res.as_ref().err())
    );
}

#[test]
fn collect_tx_signals_completes_normally_while_owner_stays_same() {
    use futures_util::{FutureExt, stream};

    let finished = zbus::Message::signal("/tx/1", PK_TX_IFACE, "Finished")
        .build(&(EXIT_SUCCESS, 0_u32))
        .expect("finished signal");
    let outcome = collect_tx_signals(
        stream::iter([finished]),
        stream::pending(),
        stream::pending(),
        ":1.old",
        None,
    )
    .now_or_never();
    assert!(matches!(
        outcome,
        Some(Ok(ref tx)) if tx.exit_code == EXIT_SUCCESS
    ));
}

#[test]
fn maps_dbus_fdo_and_method_errors() {
    let unknown = zbus::Error::FDO(Box::new(zbus::fdo::Error::ServiceUnknown(
        "The name org.freedesktop.PackageKit was not provided".to_owned(),
    )));
    assert!(matches!(
        map_dbus_error(&unknown),
        BackendError::Unavailable(_)
    ));

    let no_owner = zbus::Error::FDO(Box::new(zbus::fdo::Error::NameHasNoOwner(
        "Could not get owner of name".to_owned(),
    )));
    assert!(matches!(
        map_dbus_error(&no_owner),
        BackendError::Unavailable(_)
    ));

    let denied = zbus::Error::FDO(Box::new(zbus::fdo::Error::Failed(
        "org.freedesktop.PolicyKit1.Error.NotAuthorized".to_owned(),
    )));
    assert_eq!(map_dbus_error(&denied), BackendError::AuthorizationDenied);

    let failed = zbus::Error::FDO(Box::new(zbus::fdo::Error::Failed("boom".to_owned())));
    assert!(matches!(map_dbus_error(&failed), BackendError::Failed(_)));
}
