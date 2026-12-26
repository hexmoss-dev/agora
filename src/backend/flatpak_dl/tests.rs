use super::*;

#[test]
fn rejects_missing_shared_library_cleanly() {
    let err = FlatpakApi::load_named("libflatpak-nonexistent.so.99")
        .err()
        .expect("missing library should return Err");
    assert!(err.to_string().contains("libflatpak-nonexistent.so.99"));
}

#[test]
fn loads_and_queries_system_libflatpak_when_installed() {
    let Ok(loaded) = api() else {
        return;
    };
    let inst = Installation::open_user(loaded).expect("open user flatpak installation");
    let _ = inst.list_remotes().expect("list remotes");
    let _ = inst.list_installed_refs().expect("list installed refs");
    let _ = inst.list_unused_ref_names(None).expect("list unused refs");
    let tx = Transaction::for_installation(&inst, None).expect("create transaction");
    assert!(tx.is_empty());
}

#[test]
fn canceled_operation_error_never_continues_even_when_continue_on_error_is_set() {
    assert!(!transaction::should_continue_on_operation_error(true, true));
    assert!(!transaction::should_continue_on_operation_error(
        false, true
    ));
    assert!(transaction::should_continue_on_operation_error(true, false));
    assert!(!transaction::should_continue_on_operation_error(
        false, false
    ));
}
