#![expect(
    unsafe_code,
    reason = "libflatpak is loaded dynamically through its C ABI via libloading"
)]

use std::{
    ffi::{CStr, CString, c_char, c_int, c_uint, c_void},
    path::Path,
    ptr::{self, NonNull},
    sync::OnceLock,
};

use libappstream::{
    gio::{
        self,
        ffi::{GCancellable, GFile},
    },
    glib::{
        self,
        ffi::{GBytes, GError, GFALSE, GList, GPtrArray, GTRUE, gboolean, gpointer},
        gobject_ffi::{GObject, g_object_unref},
        translate::{FromGlib, FromGlibPtrFull, FromGlibPtrNone, ToGlibPtr},
    },
};
use thiserror::Error;

use super::BundleRefInfo;

const LIBFLATPAK_SONAME: &str = "libflatpak.so.0";

#[derive(Debug, Clone, Error)]
pub enum FlatpakLoadError {
    #[error("Flatpak library ({0}) is not installed")]
    LibraryMissing(String),
    #[error("libflatpak missing symbol: {0}")]
    MissingSymbol(String),
}

#[repr(C)]
pub struct FlatpakInstallation {
    _private: [u8; 0],
}
#[repr(C)]
pub(super) struct FlatpakRef {
    _private: [u8; 0],
}
#[repr(C)]
pub(super) struct FlatpakInstalledRef {
    _private: [u8; 0],
}
#[repr(C)]
pub(super) struct FlatpakRemoteRef {
    _private: [u8; 0],
}
#[repr(C)]
pub(super) struct FlatpakRemote {
    _private: [u8; 0],
}
#[repr(C)]
pub(super) struct FlatpakBundleRef {
    _private: [u8; 0],
}
#[repr(C)]
pub(super) struct FlatpakTransaction {
    _private: [u8; 0],
}
#[repr(C)]
pub(super) struct FlatpakTransactionOperation {
    _private: [u8; 0],
}
#[repr(C)]
pub(super) struct FlatpakTransactionProgress {
    _private: [u8; 0],
}

pub struct FlatpakApi {
    _library: libloading::Library,
    pub(super) error_quark: unsafe extern "C" fn() -> u32,
    pub(super) installation_new_user:
        unsafe extern "C" fn(*mut GCancellable, *mut *mut GError) -> *mut FlatpakInstallation,
    pub(super) installation_new_system:
        unsafe extern "C" fn(*mut GCancellable, *mut *mut GError) -> *mut FlatpakInstallation,
    pub(super) installation_list_installed_refs: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut GPtrArray,
    pub(super) installation_list_unused_refs: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *const c_char,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut GPtrArray,
    pub(super) installation_list_remotes: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut GPtrArray,
    pub(super) installation_list_installed_refs_for_update: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut GCancellable,
        *mut *mut GError,
    )
        -> *mut GPtrArray,
    pub(super) installation_fetch_remote_ref_sync: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *const c_char,
        c_int,
        *const c_char,
        *const c_char,
        *const c_char,
        *mut GCancellable,
        *mut *mut GError,
    )
        -> *mut FlatpakRemoteRef,
    pub(super) installation_update_appstream_full_sync: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *const c_char,
        *const c_char,
        *const c_void,
        gpointer,
        *mut gboolean,
        *mut GCancellable,
        *mut *mut GError,
    ) -> gboolean,
    pub(super) installation_get_remote_by_name: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *const c_char,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut FlatpakRemote,
    pub(super) installation_add_remote: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut FlatpakRemote,
        gboolean,
        *mut GCancellable,
        *mut *mut GError,
    ) -> gboolean,
    pub(super) installation_modify_remote: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut FlatpakRemote,
        *mut GCancellable,
        *mut *mut GError,
    ) -> gboolean,
    pub(super) installation_remove_remote: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *const c_char,
        *mut GCancellable,
        *mut *mut GError,
    ) -> gboolean,
    pub(super) ref_format_ref: unsafe extern "C" fn(*mut FlatpakRef) -> *mut c_char,
    pub(super) ref_get_name: unsafe extern "C" fn(*mut FlatpakRef) -> *const c_char,
    pub(super) ref_get_arch: unsafe extern "C" fn(*mut FlatpakRef) -> *const c_char,
    pub(super) ref_get_branch: unsafe extern "C" fn(*mut FlatpakRef) -> *const c_char,
    pub(super) ref_get_kind: unsafe extern "C" fn(*mut FlatpakRef) -> c_int,
    pub(super) installed_ref_get_origin:
        unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    pub(super) installed_ref_get_installed_size:
        unsafe extern "C" fn(*mut FlatpakInstalledRef) -> u64,
    pub(super) installed_ref_get_latest_commit:
        unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    pub(super) installed_ref_get_appdata_name:
        unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    pub(super) installed_ref_get_appdata_summary:
        unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    pub(super) installed_ref_get_appdata_version:
        unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    pub(super) installed_ref_get_eol:
        unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    pub(super) installed_ref_load_metadata: unsafe extern "C" fn(
        *mut FlatpakInstalledRef,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut GBytes,
    pub(super) remote_ref_get_download_size: unsafe extern "C" fn(*mut FlatpakRemoteRef) -> u64,
    pub(super) remote_ref_get_metadata: unsafe extern "C" fn(*mut FlatpakRemoteRef) -> *mut GBytes,
    pub(super) remote_new: unsafe extern "C" fn(*const c_char) -> *mut FlatpakRemote,
    pub(super) remote_new_from_file:
        unsafe extern "C" fn(*const c_char, *mut GBytes, *mut *mut GError) -> *mut FlatpakRemote,
    pub(super) remote_get_name: unsafe extern "C" fn(*mut FlatpakRemote) -> *const c_char,
    pub(super) remote_get_url: unsafe extern "C" fn(*mut FlatpakRemote) -> *mut c_char,
    pub(super) remote_set_url: unsafe extern "C" fn(*mut FlatpakRemote, *const c_char),
    pub(super) remote_get_title: unsafe extern "C" fn(*mut FlatpakRemote) -> *mut c_char,
    pub(super) remote_set_title: unsafe extern "C" fn(*mut FlatpakRemote, *const c_char),
    pub(super) remote_get_comment: unsafe extern "C" fn(*mut FlatpakRemote) -> *mut c_char,
    pub(super) remote_get_description: unsafe extern "C" fn(*mut FlatpakRemote) -> *mut c_char,
    pub(super) remote_get_disabled: unsafe extern "C" fn(*mut FlatpakRemote) -> gboolean,
    pub(super) remote_set_disabled: unsafe extern "C" fn(*mut FlatpakRemote, gboolean),
    pub(super) bundle_ref_new:
        unsafe extern "C" fn(*mut GFile, *mut *mut GError) -> *mut FlatpakBundleRef,
    pub(super) bundle_ref_get_origin: unsafe extern "C" fn(*mut FlatpakBundleRef) -> *mut c_char,
    pub(super) transaction_new_for_installation: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut GCancellable,
        *mut *mut GError,
    )
        -> *mut FlatpakTransaction,
    pub(super) transaction_add_default_dependency_sources:
        unsafe extern "C" fn(*mut FlatpakTransaction),
    pub(super) transaction_is_empty: unsafe extern "C" fn(*mut FlatpakTransaction) -> gboolean,
    pub(super) transaction_get_operations:
        unsafe extern "C" fn(*mut FlatpakTransaction) -> *mut GList,
    pub(super) transaction_add_install: unsafe extern "C" fn(
        *mut FlatpakTransaction,
        *const c_char,
        *const c_char,
        *const *const c_char,
        *mut *mut GError,
    ) -> gboolean,
    pub(super) transaction_add_uninstall:
        unsafe extern "C" fn(*mut FlatpakTransaction, *const c_char, *mut *mut GError) -> gboolean,
    pub(super) transaction_add_update: unsafe extern "C" fn(
        *mut FlatpakTransaction,
        *const c_char,
        *const *const c_char,
        *const c_char,
        *mut *mut GError,
    ) -> gboolean,
    pub(super) transaction_add_install_flatpakref:
        unsafe extern "C" fn(*mut FlatpakTransaction, *mut GBytes, *mut *mut GError) -> gboolean,
    pub(super) transaction_add_install_bundle: unsafe extern "C" fn(
        *mut FlatpakTransaction,
        *mut GFile,
        *mut GBytes,
        *mut *mut GError,
    ) -> gboolean,
    pub(super) transaction_run: unsafe extern "C" fn(
        *mut FlatpakTransaction,
        *mut GCancellable,
        *mut *mut GError,
    ) -> gboolean,
    pub(super) progress_set_update_frequency:
        unsafe extern "C" fn(*mut FlatpakTransactionProgress, c_uint),
    pub(super) progress_get_status:
        unsafe extern "C" fn(*mut FlatpakTransactionProgress) -> *mut c_char,
    pub(super) progress_get_is_estimating:
        unsafe extern "C" fn(*mut FlatpakTransactionProgress) -> gboolean,
    pub(super) progress_get_progress:
        unsafe extern "C" fn(*mut FlatpakTransactionProgress) -> c_int,
}

// SAFETY: Function pointers loaded once into a process-lifetime OnceLock are immutable and safe to send across threads.
unsafe impl Send for FlatpakApi {}
// SAFETY: Function pointers loaded once into a process-lifetime OnceLock are immutable and safe to share across threads.
unsafe impl Sync for FlatpakApi {}

static API: OnceLock<Result<FlatpakApi, FlatpakLoadError>> = OnceLock::new();

pub fn api() -> Result<&'static FlatpakApi, &'static FlatpakLoadError> {
    API.get_or_init(|| FlatpakApi::load_named(LIBFLATPAK_SONAME))
        .as_ref()
}

fn load_symbol<T: Copy>(lib: &libloading::Library, name: &[u8]) -> Result<T, FlatpakLoadError> {
    // SAFETY: Each requested symbol name and function pointer signature matches the libflatpak.so.0 C ABI.
    unsafe { lib.get::<T>(name) }
        .map(|sym| *sym)
        .map_err(|err| FlatpakLoadError::MissingSymbol(err.to_string()))
}

impl FlatpakApi {
    #[expect(
        clippy::too_many_lines,
        reason = "flat symbol resolution table for libflatpak.so.0"
    )]
    pub fn load_named(soname: &str) -> Result<Self, FlatpakLoadError> {
        // SAFETY: Loading libflatpak by soname invokes only standard dynamic library initialization.
        let library = unsafe { libloading::Library::new(soname) }
            .map_err(|_| FlatpakLoadError::LibraryMissing(soname.to_owned()))?;
        Ok(Self {
            error_quark: load_symbol(&library, b"flatpak_error_quark\0")?,
            installation_new_user: load_symbol(&library, b"flatpak_installation_new_user\0")?,
            installation_new_system: load_symbol(&library, b"flatpak_installation_new_system\0")?,
            installation_list_installed_refs: load_symbol(
                &library,
                b"flatpak_installation_list_installed_refs\0",
            )?,
            installation_list_unused_refs: load_symbol(
                &library,
                b"flatpak_installation_list_unused_refs\0",
            )?,
            installation_list_remotes: load_symbol(
                &library,
                b"flatpak_installation_list_remotes\0",
            )?,
            installation_list_installed_refs_for_update: load_symbol(
                &library,
                b"flatpak_installation_list_installed_refs_for_update\0",
            )?,
            installation_fetch_remote_ref_sync: load_symbol(
                &library,
                b"flatpak_installation_fetch_remote_ref_sync\0",
            )?,
            installation_update_appstream_full_sync: load_symbol(
                &library,
                b"flatpak_installation_update_appstream_full_sync\0",
            )?,
            installation_get_remote_by_name: load_symbol(
                &library,
                b"flatpak_installation_get_remote_by_name\0",
            )?,
            installation_add_remote: load_symbol(&library, b"flatpak_installation_add_remote\0")?,
            installation_modify_remote: load_symbol(
                &library,
                b"flatpak_installation_modify_remote\0",
            )?,
            installation_remove_remote: load_symbol(
                &library,
                b"flatpak_installation_remove_remote\0",
            )?,
            ref_format_ref: load_symbol(&library, b"flatpak_ref_format_ref\0")?,
            ref_get_name: load_symbol(&library, b"flatpak_ref_get_name\0")?,
            ref_get_arch: load_symbol(&library, b"flatpak_ref_get_arch\0")?,
            ref_get_branch: load_symbol(&library, b"flatpak_ref_get_branch\0")?,
            ref_get_kind: load_symbol(&library, b"flatpak_ref_get_kind\0")?,
            installed_ref_get_origin: load_symbol(&library, b"flatpak_installed_ref_get_origin\0")?,
            installed_ref_get_installed_size: load_symbol(
                &library,
                b"flatpak_installed_ref_get_installed_size\0",
            )?,
            installed_ref_get_latest_commit: load_symbol(
                &library,
                b"flatpak_installed_ref_get_latest_commit\0",
            )?,
            installed_ref_get_appdata_name: load_symbol(
                &library,
                b"flatpak_installed_ref_get_appdata_name\0",
            )?,
            installed_ref_get_appdata_summary: load_symbol(
                &library,
                b"flatpak_installed_ref_get_appdata_summary\0",
            )?,
            installed_ref_get_appdata_version: load_symbol(
                &library,
                b"flatpak_installed_ref_get_appdata_version\0",
            )?,
            installed_ref_get_eol: load_symbol(&library, b"flatpak_installed_ref_get_eol\0")?,
            installed_ref_load_metadata: load_symbol(
                &library,
                b"flatpak_installed_ref_load_metadata\0",
            )?,
            remote_ref_get_download_size: load_symbol(
                &library,
                b"flatpak_remote_ref_get_download_size\0",
            )?,
            remote_ref_get_metadata: load_symbol(&library, b"flatpak_remote_ref_get_metadata\0")?,
            remote_new: load_symbol(&library, b"flatpak_remote_new\0")?,
            remote_new_from_file: load_symbol(&library, b"flatpak_remote_new_from_file\0")?,
            remote_get_name: load_symbol(&library, b"flatpak_remote_get_name\0")?,
            remote_get_url: load_symbol(&library, b"flatpak_remote_get_url\0")?,
            remote_set_url: load_symbol(&library, b"flatpak_remote_set_url\0")?,
            remote_get_title: load_symbol(&library, b"flatpak_remote_get_title\0")?,
            remote_set_title: load_symbol(&library, b"flatpak_remote_set_title\0")?,
            remote_get_comment: load_symbol(&library, b"flatpak_remote_get_comment\0")?,
            remote_get_description: load_symbol(&library, b"flatpak_remote_get_description\0")?,
            remote_get_disabled: load_symbol(&library, b"flatpak_remote_get_disabled\0")?,
            remote_set_disabled: load_symbol(&library, b"flatpak_remote_set_disabled\0")?,
            bundle_ref_new: load_symbol(&library, b"flatpak_bundle_ref_new\0")?,
            bundle_ref_get_origin: load_symbol(&library, b"flatpak_bundle_ref_get_origin\0")?,
            transaction_new_for_installation: load_symbol(
                &library,
                b"flatpak_transaction_new_for_installation\0",
            )?,
            transaction_add_default_dependency_sources: load_symbol(
                &library,
                b"flatpak_transaction_add_default_dependency_sources\0",
            )?,
            transaction_is_empty: load_symbol(&library, b"flatpak_transaction_is_empty\0")?,
            transaction_get_operations: load_symbol(
                &library,
                b"flatpak_transaction_get_operations\0",
            )?,
            transaction_add_install: load_symbol(&library, b"flatpak_transaction_add_install\0")?,
            transaction_add_uninstall: load_symbol(
                &library,
                b"flatpak_transaction_add_uninstall\0",
            )?,
            transaction_add_update: load_symbol(&library, b"flatpak_transaction_add_update\0")?,
            transaction_add_install_flatpakref: load_symbol(
                &library,
                b"flatpak_transaction_add_install_flatpakref\0",
            )?,
            transaction_add_install_bundle: load_symbol(
                &library,
                b"flatpak_transaction_add_install_bundle\0",
            )?,
            transaction_run: load_symbol(&library, b"flatpak_transaction_run\0")?,
            progress_set_update_frequency: load_symbol(
                &library,
                b"flatpak_transaction_progress_set_update_frequency\0",
            )?,
            progress_get_status: load_symbol(
                &library,
                b"flatpak_transaction_progress_get_status\0",
            )?,
            progress_get_is_estimating: load_symbol(
                &library,
                b"flatpak_transaction_progress_get_is_estimating\0",
            )?,
            progress_get_progress: load_symbol(
                &library,
                b"flatpak_transaction_progress_get_progress\0",
            )?,
            _library: library,
        })
    }

    pub fn error_quark(&self) -> glib::Quark {
        // SAFETY: flatpak_error_quark takes no arguments and returns a valid GLib quark.
        unsafe { glib::Quark::from_glib((self.error_quark)()) }
    }

    pub fn inspect_bundle(&self, path: &Path) -> Result<BundleRefInfo, glib::Error> {
        let file = gio::File::for_path(path);
        let mut err = ptr::null_mut();
        // SAFETY: file stays alive for this call and err is a valid out-pointer.
        let raw = unsafe { (self.bundle_ref_new)(file.to_glib_none().0, &raw mut err) };
        let bundle = OwnedGObject(take_gobject_result(raw, err)?);
        let base = bundle.as_ptr().cast::<FlatpakRef>();
        // SAFETY: bundle holds a valid FlatpakBundleRef (a FlatpakRef subtype) for the duration of these getters.
        let info = unsafe {
            BundleRefInfo {
                name: peek_gstring((self.ref_get_name)(base)),
                branch: peek_gstring((self.ref_get_branch)(base)),
                origin: take_gstring((self.bundle_ref_get_origin)(bundle.as_ptr())),
            }
        };
        Ok(info)
    }
}

pub(super) struct OwnedGObject<T>(pub(super) NonNull<T>);

impl<T> OwnedGObject<T> {
    pub(super) const fn as_ptr(&self) -> *mut T {
        self.0.as_ptr()
    }
}

impl<T> Drop for OwnedGObject<T> {
    fn drop(&mut self) {
        // SAFETY: OwnedGObject holds a valid owning reference to a GObject subtype.
        unsafe { g_object_unref(self.0.as_ptr().cast::<GObject>()) };
    }
}

pub(super) struct OwnedPtrArray(NonNull<GPtrArray>);

impl OwnedPtrArray {
    fn from_raw(ptr: *mut GPtrArray) -> Option<Self> {
        NonNull::new(ptr).map(Self)
    }

    pub(super) fn as_slice(&self) -> &[gpointer] {
        // SAFETY: OwnedPtrArray owns a valid GPtrArray whose pdata contains arr.len pointers.
        unsafe {
            let arr = self.0.as_ref();
            if arr.pdata.is_null() || arr.len == 0 {
                &[]
            } else {
                std::slice::from_raw_parts(arr.pdata, arr.len as usize)
            }
        }
    }
}

impl Drop for OwnedPtrArray {
    fn drop(&mut self) {
        // SAFETY: OwnedPtrArray holds a valid owning reference to a GPtrArray.
        unsafe { glib::ffi::g_ptr_array_unref(self.0.as_ptr()) };
    }
}

pub(super) fn cancellable_ptr(cancellable: Option<&gio::Cancellable>) -> *mut GCancellable {
    cancellable.map_or(ptr::null_mut(), |item| item.to_glib_none().0)
}

pub(super) const fn gbool(value: bool) -> gboolean {
    if value { GTRUE } else { GFALSE }
}

pub(super) fn to_cstring(value: &str) -> Result<CString, glib::Error> {
    CString::new(value)
        .map_err(|_| glib::Error::new(gio::IOErrorEnum::InvalidArgument, "interior NUL byte"))
}

pub(super) fn take_gobject_result<T>(
    ptr: *mut T,
    err: *mut GError,
) -> Result<NonNull<T>, glib::Error> {
    if !err.is_null() {
        // SAFETY: err is a non-null GError transferred by the failing libflatpak C call.
        return Err(unsafe { glib::Error::from_glib_full(err) });
    }
    NonNull::new(ptr).ok_or_else(|| glib::Error::new(gio::IOErrorEnum::Failed, "null return"))
}

pub(super) fn take_ptr_array(
    ptr: *mut GPtrArray,
    err: *mut GError,
) -> Result<OwnedPtrArray, glib::Error> {
    if !err.is_null() {
        // SAFETY: err is a non-null GError transferred by the failing libflatpak C call.
        return Err(unsafe { glib::Error::from_glib_full(err) });
    }
    OwnedPtrArray::from_raw(ptr)
        .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::Failed, "null pointer array"))
}

pub(super) fn check_gboolean(ok: gboolean, err: *mut GError) -> Result<(), glib::Error> {
    if !err.is_null() {
        // SAFETY: err is a non-null GError transferred by the failing libflatpak C call.
        return Err(unsafe { glib::Error::from_glib_full(err) });
    }
    if ok == GFALSE {
        return Err(glib::Error::new(
            gio::IOErrorEnum::Failed,
            "libflatpak operation returned false",
        ));
    }
    Ok(())
}

pub(super) unsafe fn peek_gstring(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees non-null ptr points to a valid NUL-terminated C string.
    let text = unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned();
    Some(text)
}

pub(super) unsafe fn take_gstring(ptr: *mut c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees non-null ptr is an owned GLib-allocated NUL-terminated C string.
    let text = unsafe {
        let text = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        glib::ffi::g_free(ptr.cast::<c_void>());
        text
    };
    Some(text)
}

pub(super) unsafe fn read_borrowed_gbytes_utf8(ptr: *mut GBytes) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees non-null ptr points to a valid borrowed GBytes.
    let bytes = unsafe { glib::Bytes::from_glib_none(ptr) };
    String::from_utf8(bytes.to_vec()).ok()
}
