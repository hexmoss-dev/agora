#![expect(
    unsafe_code,
    reason = "FlatpakTransaction and GSignal callbacks cross libflatpak's C ABI"
)]

use std::{
    ffi::{CStr, c_char, c_int, c_void},
    panic::catch_unwind,
    path::Path,
    ptr,
    sync::Arc,
};

use libappstream::{
    gio,
    glib::{
        self,
        error::ErrorDomain,
        ffi::{GError, GFALSE, GTRUE, gboolean, gpointer},
        gobject_ffi::{GClosure, GObject, g_object_unref, g_signal_connect_data},
        translate::{IntoGlib, ToGlibPtr},
    },
};

use super::{
    Installation, ProgressSnapshot, TransactionHooks,
    ffi::{
        FlatpakApi, FlatpakTransaction, FlatpakTransactionOperation, FlatpakTransactionProgress,
        OwnedGObject, cancellable_ptr, check_gboolean, gbool, peek_gstring, take_gobject_result,
        take_gstring, to_cstring,
    },
};

pub struct Transaction {
    api: &'static FlatpakApi,
    raw: OwnedGObject<FlatpakTransaction>,
}

impl Transaction {
    pub fn for_installation(
        inst: &Installation,
        cancellable: Option<&gio::Cancellable>,
    ) -> Result<Self, glib::Error> {
        let mut err = ptr::null_mut();
        // SAFETY: inst.raw is a valid FlatpakInstallation; cancellable_ptr borrows cancellable for this call.
        let raw = unsafe {
            (inst.api.transaction_new_for_installation)(
                inst.raw.as_ptr(),
                cancellable_ptr(cancellable),
                &raw mut err,
            )
        };
        take_gobject_result(raw, err).map(|ptr| Self {
            api: inst.api,
            raw: OwnedGObject(ptr),
        })
    }

    pub fn add_default_dependency_sources(&self) {
        // SAFETY: self.raw holds a valid FlatpakTransaction.
        unsafe { (self.api.transaction_add_default_dependency_sources)(self.raw.as_ptr()) };
    }

    pub fn is_empty(&self) -> bool {
        // SAFETY: self.raw holds a valid FlatpakTransaction.
        unsafe { (self.api.transaction_is_empty)(self.raw.as_ptr()) != GFALSE }
    }

    pub fn add_install(&self, remote: &str, ref_name: &str) -> Result<(), glib::Error> {
        let c_remote = to_cstring(remote)?;
        let c_ref = to_cstring(ref_name)?;
        let empty_subpaths: [*const c_char; 1] = [ptr::null()];
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakTransaction; C strings and null-terminated empty_subpaths stay alive for this call.
        let ok = unsafe {
            (self.api.transaction_add_install)(
                self.raw.as_ptr(),
                c_remote.as_ptr(),
                c_ref.as_ptr(),
                empty_subpaths.as_ptr(),
                &raw mut err,
            )
        };
        check_gboolean(ok, err)
    }

    pub fn add_uninstall(&self, ref_name: &str) -> Result<(), glib::Error> {
        let c_ref = to_cstring(ref_name)?;
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakTransaction and c_ref stays alive for this call.
        let ok = unsafe {
            (self.api.transaction_add_uninstall)(self.raw.as_ptr(), c_ref.as_ptr(), &raw mut err)
        };
        check_gboolean(ok, err)
    }

    pub fn add_update(&self, ref_name: &str) -> Result<(), glib::Error> {
        let c_ref = to_cstring(ref_name)?;
        let empty_subpaths: [*const c_char; 1] = [ptr::null()];
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakTransaction; c_ref and null-terminated empty_subpaths stay alive for this call.
        let ok = unsafe {
            (self.api.transaction_add_update)(
                self.raw.as_ptr(),
                c_ref.as_ptr(),
                empty_subpaths.as_ptr(),
                ptr::null(),
                &raw mut err,
            )
        };
        check_gboolean(ok, err)
    }

    pub fn add_install_flatpakref(&self, data: Vec<u8>) -> Result<(), glib::Error> {
        let bytes = glib::Bytes::from_owned(data);
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakTransaction and bytes stays alive for this call.
        let ok = unsafe {
            (self.api.transaction_add_install_flatpakref)(
                self.raw.as_ptr(),
                bytes.to_glib_none().0,
                &raw mut err,
            )
        };
        check_gboolean(ok, err)
    }

    pub fn add_install_bundle(&self, path: &Path) -> Result<(), glib::Error> {
        let file = gio::File::for_path(path);
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakTransaction and file stays alive for this call.
        let ok = unsafe {
            (self.api.transaction_add_install_bundle)(
                self.raw.as_ptr(),
                file.to_glib_none().0,
                ptr::null_mut(),
                &raw mut err,
            )
        };
        check_gboolean(ok, err)
    }

    pub fn connect_signals(&self, hooks: TransactionHooks) {
        let obj = self.raw.as_ptr().cast::<GObject>();

        let ready_data = Box::into_raw(Box::new(ReadyData {
            api: self.api,
            on_ready: hooks.on_ready,
        }));
        connect_signal(
            obj,
            c"ready",
            ready_trampoline as *const (),
            ready_data.cast::<c_void>(),
            drop_boxed::<ReadyData>,
        );

        let new_op_data = Box::into_raw(Box::new(NewOpData {
            api: self.api,
            update_interval_ms: hooks.update_interval_ms,
            on_progress: hooks.on_progress,
        }));
        connect_signal(
            obj,
            c"new-operation",
            new_op_trampoline as *const (),
            new_op_data.cast::<c_void>(),
            drop_boxed::<NewOpData>,
        );

        let done_data = Box::into_raw(Box::new(hooks.on_operation_done));
        connect_signal(
            obj,
            c"operation-done",
            op_done_trampoline as *const (),
            done_data.cast::<c_void>(),
            drop_boxed::<Arc<dyn Fn() + Send + Sync>>,
        );

        let error_data = Box::into_raw(Box::new(ErrorData {
            continue_on_error: hooks.continue_on_error,
            on_operation_error: hooks.on_operation_error,
        }));
        connect_signal(
            obj,
            c"operation-error",
            op_error_trampoline as *const (),
            error_data.cast::<c_void>(),
            drop_boxed::<ErrorData>,
        );
    }

    pub fn run(&self, cancellable: Option<&gio::Cancellable>) -> Result<(), glib::Error> {
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakTransaction; cancellable_ptr borrows cancellable for this call.
        let ok = unsafe {
            (self.api.transaction_run)(
                self.raw.as_ptr(),
                cancellable_ptr(cancellable),
                &raw mut err,
            )
        };
        check_gboolean(ok, err)
    }
}

struct ReadyData {
    api: &'static FlatpakApi,
    on_ready: Arc<dyn Fn(usize) + Send + Sync>,
}

struct NewOpData {
    api: &'static FlatpakApi,
    update_interval_ms: u32,
    on_progress: Arc<dyn Fn(ProgressSnapshot) + Send + Sync>,
}

struct ProgressChangedData {
    api: &'static FlatpakApi,
    on_progress: Arc<dyn Fn(ProgressSnapshot) + Send + Sync>,
}

struct ErrorData {
    continue_on_error: bool,
    on_operation_error: Arc<dyn Fn(String) + Send + Sync>,
}

fn connect_signal(
    obj: *mut GObject,
    signal: &CStr,
    handler: *const (),
    data: gpointer,
    destroy: unsafe extern "C" fn(gpointer, *mut GClosure),
) {
    // SAFETY: Callers supply a valid GObject, a matching GCallback trampoline, and Box-allocated user data paired with its destroy notifier.
    unsafe {
        let callback: unsafe extern "C" fn() = std::mem::transmute(handler);
        let handler_id = g_signal_connect_data(
            obj.cast(),
            signal.as_ptr(),
            Some(callback),
            data,
            Some(destroy),
            0,
        );
        if handler_id == 0 {
            tracing::warn!("failed to connect libflatpak signal {:?}", signal);
            destroy(data, ptr::null_mut());
        }
    }
}

unsafe extern "C" fn drop_boxed<T>(data: gpointer, _closure: *mut GClosure) {
    if !data.is_null() {
        // SAFETY: data was produced by Box::into_raw::<T> for this signal and GObject invokes the destroy notifier at most once.
        drop(unsafe { Box::from_raw(data.cast::<T>()) });
    }
}

unsafe extern "C" fn unref_gobject(ptr: gpointer) {
    if !ptr.is_null() {
        // SAFETY: g_list_free_full passes each owned GObject element from transaction_get_operations.
        unsafe { g_object_unref(ptr.cast::<GObject>()) };
    }
}

unsafe extern "C" fn ready_trampoline(tx: *mut FlatpakTransaction, data: gpointer) -> gboolean {
    let _ = catch_unwind(|| {
        // SAFETY: data is the ReadyData pointer registered with this signal, and tx is a valid FlatpakTransaction.
        let (state, count) = unsafe {
            let state = &*data.cast::<ReadyData>();
            let list = (state.api.transaction_get_operations)(tx);
            let mut count = 0_usize;
            let mut cursor = list;
            while !cursor.is_null() {
                count += 1;
                cursor = (*cursor).next;
            }
            if !list.is_null() {
                glib::ffi::g_list_free_full(list, Some(unref_gobject));
            }
            (state, count)
        };
        (state.on_ready)(count);
    });
    GTRUE
}

unsafe extern "C" fn new_op_trampoline(
    _tx: *mut FlatpakTransaction,
    _op: *mut FlatpakTransactionOperation,
    progress: *mut FlatpakTransactionProgress,
    data: gpointer,
) {
    let _ = catch_unwind(|| {
        // SAFETY: data is the NewOpData pointer registered with this signal, and progress is a valid FlatpakTransactionProgress.
        let state = unsafe {
            let state = &*data.cast::<NewOpData>();
            (state.api.progress_set_update_frequency)(progress, state.update_interval_ms);
            state
        };
        let changed_data = Box::into_raw(Box::new(ProgressChangedData {
            api: state.api,
            on_progress: Arc::clone(&state.on_progress),
        }));
        connect_signal(
            progress.cast::<GObject>(),
            c"changed",
            progress_changed_trampoline as *const (),
            changed_data.cast::<c_void>(),
            drop_boxed::<ProgressChangedData>,
        );
    });
}

unsafe extern "C" fn progress_changed_trampoline(
    progress: *mut FlatpakTransactionProgress,
    data: gpointer,
) {
    let _ = catch_unwind(|| {
        // SAFETY: data is the ProgressChangedData pointer registered with this signal, and progress is a valid FlatpakTransactionProgress.
        let (state, snapshot) = unsafe {
            let state = &*data.cast::<ProgressChangedData>();
            let pct = (state.api.progress_get_progress)(progress);
            let estimating = (state.api.progress_get_is_estimating)(progress) != GFALSE;
            let status = take_gstring((state.api.progress_get_status)(progress));
            (
                state,
                ProgressSnapshot {
                    progress: pct,
                    estimating,
                    status,
                },
            )
        };
        (state.on_progress)(snapshot);
    });
}

unsafe extern "C" fn op_done_trampoline(
    _tx: *mut FlatpakTransaction,
    _op: *mut FlatpakTransactionOperation,
    _commit: *const c_char,
    _result: c_int,
    data: gpointer,
) {
    let _ = catch_unwind(|| {
        // SAFETY: data is the Arc callback pointer registered with this signal handler.
        let cb = unsafe { &*data.cast::<Arc<dyn Fn() + Send + Sync>>() };
        cb();
    });
}

pub(super) const fn should_continue_on_operation_error(
    continue_on_error: bool,
    is_cancelled: bool,
) -> bool {
    continue_on_error && !is_cancelled
}

unsafe extern "C" fn op_error_trampoline(
    _tx: *mut FlatpakTransaction,
    _op: *mut FlatpakTransactionOperation,
    error: *const GError,
    _details: c_int,
    data: gpointer,
) -> gboolean {
    let cont = catch_unwind(|| {
        // SAFETY: data is the ErrorData pointer registered with this signal; error is checked non-null before reading its fields.
        let (state, msg, is_cancelled) = unsafe {
            let state = &*data.cast::<ErrorData>();
            if error.is_null() {
                (state, "Flatpak operation failed".to_owned(), false)
            } else {
                let cancelled = (*error).domain == gio::IOErrorEnum::domain().into_glib()
                    && (*error).code == gio::IOErrorEnum::Cancelled.into_glib();
                let msg = peek_gstring((*error).message)
                    .unwrap_or_else(|| "Flatpak operation failed".to_owned());
                (state, msg, cancelled)
            }
        };
        if is_cancelled {
            return should_continue_on_operation_error(state.continue_on_error, true);
        }
        tracing::warn!("flatpak transaction operation error: {msg}");
        (state.on_operation_error)(msg);
        should_continue_on_operation_error(state.continue_on_error, false)
    })
    .unwrap_or(false);
    gbool(cont)
}
