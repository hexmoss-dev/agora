#![expect(
    unsafe_code,
    reason = "libflatpak is loaded dynamically through its C ABI via libloading"
)]

use std::{
    ffi::{CStr, CString, c_char, c_int, c_uint, c_void},
    panic::catch_unwind,
    path::Path,
    ptr::{self, NonNull},
    sync::{Arc, OnceLock},
};

use gio::ffi::{GCancellable, GFile};
use glib::{
    ffi::{GBytes, GError, GFALSE, GList, GPtrArray, GTRUE, gboolean, gpointer},
    gobject_ffi::{GClosure, GObject, g_object_unref, g_signal_connect_data},
    translate::{FromGlibPtrFull, ToGlibPtr},
};

use crate::model::BackendAvailability;

const LIBFLATPAK_SONAME: &str = "libflatpak.so.0";

#[repr(C)]
pub struct FlatpakInstallation {
    _private: [u8; 0],
}
#[repr(C)]
struct FlatpakRef {
    _private: [u8; 0],
}
#[repr(C)]
struct FlatpakInstalledRef {
    _private: [u8; 0],
}
#[repr(C)]
struct FlatpakRemoteRef {
    _private: [u8; 0],
}
#[repr(C)]
struct FlatpakRemote {
    _private: [u8; 0],
}
#[repr(C)]
struct FlatpakBundleRef {
    _private: [u8; 0],
}
#[repr(C)]
struct FlatpakTransaction {
    _private: [u8; 0],
}
#[repr(C)]
struct FlatpakTransactionOperation {
    _private: [u8; 0],
}
#[repr(C)]
struct FlatpakTransactionProgress {
    _private: [u8; 0],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind {
    App,
    Runtime,
    Other,
}

impl RefKind {
    fn from_raw(value: c_int) -> Self {
        match value {
            0 => Self::App,
            1 => Self::Runtime,
            _ => Self::Other,
        }
    }

    fn to_raw(self) -> c_int {
        match self {
            Self::App => 0,
            Self::Runtime => 1,
            Self::Other => -1,
        }
    }
}

pub struct InstalledRefInfo {
    pub ref_name: String,
    pub name: String,
    pub branch: String,
    pub origin: String,
    pub kind: RefKind,
    pub installed_size: u64,
    pub appdata_name: Option<String>,
    pub appdata_summary: Option<String>,
    pub appdata_version: Option<String>,
    pub eol: Option<String>,
    pub metadata_ini: Option<String>,
}

pub struct RemoteInfo {
    pub id: String,
    pub title: Option<String>,
    pub url: Option<String>,
    pub comment: Option<String>,
    pub description: Option<String>,
    pub disabled: bool,
}

pub struct UpdateRefInfo {
    pub ref_name: String,
    pub name: String,
    pub arch: Option<String>,
    pub branch: String,
    pub origin: String,
    pub kind: RefKind,
    pub appdata_name: Option<String>,
    pub appdata_summary: Option<String>,
    pub appdata_version: Option<String>,
    pub latest_commit: Option<String>,
}

pub struct BundleRefInfo {
    pub name: Option<String>,
    pub branch: Option<String>,
    pub origin: Option<String>,
}

pub struct ProgressSnapshot {
    pub progress: i32,
    pub estimating: bool,
    pub status: Option<String>,
}

pub struct TransactionHooks {
    pub update_interval_ms: u32,
    pub on_ready: Arc<dyn Fn(usize) + Send + Sync>,
    pub on_progress: Arc<dyn Fn(ProgressSnapshot) + Send + Sync>,
    pub on_operation_done: Arc<dyn Fn() + Send + Sync>,
    pub continue_on_error: bool,
}

pub struct FlatpakApi {
    _library: libloading::Library,
    installation_new_user:
        unsafe extern "C" fn(*mut GCancellable, *mut *mut GError) -> *mut FlatpakInstallation,
    installation_new_system:
        unsafe extern "C" fn(*mut GCancellable, *mut *mut GError) -> *mut FlatpakInstallation,
    installation_list_installed_refs: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut GPtrArray,
    installation_list_unused_refs: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *const c_char,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut GPtrArray,
    installation_list_remotes: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut GPtrArray,
    installation_list_installed_refs_for_update: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut GPtrArray,
    installation_fetch_remote_ref_sync: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *const c_char,
        c_int,
        *const c_char,
        *const c_char,
        *const c_char,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut FlatpakRemoteRef,
    installation_update_appstream_full_sync: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *const c_char,
        *const c_char,
        *const c_void,
        gpointer,
        *mut gboolean,
        *mut GCancellable,
        *mut *mut GError,
    ) -> gboolean,
    installation_get_remote_by_name: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *const c_char,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut FlatpakRemote,
    installation_add_remote: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut FlatpakRemote,
        gboolean,
        *mut GCancellable,
        *mut *mut GError,
    ) -> gboolean,
    installation_modify_remote: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut FlatpakRemote,
        *mut GCancellable,
        *mut *mut GError,
    ) -> gboolean,
    installation_remove_remote: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *const c_char,
        *mut GCancellable,
        *mut *mut GError,
    ) -> gboolean,
    ref_format_ref: unsafe extern "C" fn(*mut FlatpakRef) -> *mut c_char,
    ref_get_name: unsafe extern "C" fn(*mut FlatpakRef) -> *const c_char,
    ref_get_arch: unsafe extern "C" fn(*mut FlatpakRef) -> *const c_char,
    ref_get_branch: unsafe extern "C" fn(*mut FlatpakRef) -> *const c_char,
    ref_get_kind: unsafe extern "C" fn(*mut FlatpakRef) -> c_int,
    installed_ref_get_origin: unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    installed_ref_get_installed_size: unsafe extern "C" fn(*mut FlatpakInstalledRef) -> u64,
    installed_ref_get_latest_commit:
        unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    installed_ref_get_appdata_name: unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    installed_ref_get_appdata_summary:
        unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    installed_ref_get_appdata_version:
        unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    installed_ref_get_eol: unsafe extern "C" fn(*mut FlatpakInstalledRef) -> *const c_char,
    installed_ref_load_metadata: unsafe extern "C" fn(
        *mut FlatpakInstalledRef,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut GBytes,
    remote_ref_get_download_size: unsafe extern "C" fn(*mut FlatpakRemoteRef) -> u64,
    remote_new: unsafe extern "C" fn(*const c_char) -> *mut FlatpakRemote,
    remote_new_from_file:
        unsafe extern "C" fn(*const c_char, *mut GBytes, *mut *mut GError) -> *mut FlatpakRemote,
    remote_get_name: unsafe extern "C" fn(*mut FlatpakRemote) -> *const c_char,
    remote_get_url: unsafe extern "C" fn(*mut FlatpakRemote) -> *mut c_char,
    remote_set_url: unsafe extern "C" fn(*mut FlatpakRemote, *const c_char),
    remote_get_title: unsafe extern "C" fn(*mut FlatpakRemote) -> *mut c_char,
    remote_set_title: unsafe extern "C" fn(*mut FlatpakRemote, *const c_char),
    remote_get_comment: unsafe extern "C" fn(*mut FlatpakRemote) -> *mut c_char,
    remote_get_description: unsafe extern "C" fn(*mut FlatpakRemote) -> *mut c_char,
    remote_get_disabled: unsafe extern "C" fn(*mut FlatpakRemote) -> gboolean,
    remote_set_disabled: unsafe extern "C" fn(*mut FlatpakRemote, gboolean),
    bundle_ref_new: unsafe extern "C" fn(*mut GFile, *mut *mut GError) -> *mut FlatpakBundleRef,
    bundle_ref_get_origin: unsafe extern "C" fn(*mut FlatpakBundleRef) -> *mut c_char,
    transaction_new_for_installation: unsafe extern "C" fn(
        *mut FlatpakInstallation,
        *mut GCancellable,
        *mut *mut GError,
    ) -> *mut FlatpakTransaction,
    transaction_add_default_dependency_sources: unsafe extern "C" fn(*mut FlatpakTransaction),
    transaction_is_empty: unsafe extern "C" fn(*mut FlatpakTransaction) -> gboolean,
    transaction_get_operations: unsafe extern "C" fn(*mut FlatpakTransaction) -> *mut GList,
    transaction_add_install: unsafe extern "C" fn(
        *mut FlatpakTransaction,
        *const c_char,
        *const c_char,
        *const *const c_char,
        *mut *mut GError,
    ) -> gboolean,
    transaction_add_uninstall:
        unsafe extern "C" fn(*mut FlatpakTransaction, *const c_char, *mut *mut GError) -> gboolean,
    transaction_add_update: unsafe extern "C" fn(
        *mut FlatpakTransaction,
        *const c_char,
        *const *const c_char,
        *const c_char,
        *mut *mut GError,
    ) -> gboolean,
    transaction_add_install_flatpakref:
        unsafe extern "C" fn(*mut FlatpakTransaction, *mut GBytes, *mut *mut GError) -> gboolean,
    transaction_add_install_bundle: unsafe extern "C" fn(
        *mut FlatpakTransaction,
        *mut GFile,
        *mut GBytes,
        *mut *mut GError,
    ) -> gboolean,
    transaction_run: unsafe extern "C" fn(
        *mut FlatpakTransaction,
        *mut GCancellable,
        *mut *mut GError,
    ) -> gboolean,
    progress_set_update_frequency: unsafe extern "C" fn(*mut FlatpakTransactionProgress, c_uint),
    progress_get_status: unsafe extern "C" fn(*mut FlatpakTransactionProgress) -> *mut c_char,
    progress_get_is_estimating: unsafe extern "C" fn(*mut FlatpakTransactionProgress) -> gboolean,
    progress_get_progress: unsafe extern "C" fn(*mut FlatpakTransactionProgress) -> c_int,
}

// Function pointers loaded once into a process-lifetime OnceLock are immutable and thread-safe.
unsafe impl Send for FlatpakApi {}
unsafe impl Sync for FlatpakApi {}

static API: OnceLock<Result<FlatpakApi, String>> = OnceLock::new();

pub fn api() -> Result<&'static FlatpakApi, &'static str> {
    API.get_or_init(|| FlatpakApi::load_named(LIBFLATPAK_SONAME))
        .as_ref()
        .map_err(String::as_str)
}

pub fn availability() -> BackendAvailability {
    match api() {
        Ok(_) => BackendAvailability::Available,
        Err(reason) => BackendAvailability::Unavailable(reason.to_owned()),
    }
}

fn load_symbol<T: Copy>(lib: &libloading::Library, name: &[u8]) -> Result<T, String> {
    unsafe { lib.get::<T>(name) }
        .map(|sym| *sym)
        .map_err(|err| format!("libflatpak missing symbol: {err}"))
}

impl FlatpakApi {
    #[expect(
        clippy::too_many_lines,
        reason = "flat symbol resolution table for libflatpak.so.0"
    )]
    pub fn load_named(soname: &str) -> Result<Self, String> {
        let library = unsafe { libloading::Library::new(soname) }
            .map_err(|_| format!("Flatpak library ({soname}) is not installed"))?;
        let api = Self {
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
        };
        Ok(api)
    }
    pub fn inspect_bundle(&self, path: &Path) -> Result<BundleRefInfo, glib::Error> {
        let file = gio::File::for_path(path);
        let mut err = ptr::null_mut();
        let raw = unsafe { (self.bundle_ref_new)(file.to_glib_none().0, &raw mut err) };
        let bundle = take_gobject_result(raw, err)?;
        let base = bundle.as_ptr().cast::<FlatpakRef>();
        let info = BundleRefInfo {
            name: unsafe { peek_gstring((self.ref_get_name)(base)) },
            branch: unsafe { peek_gstring((self.ref_get_branch)(base)) },
            origin: unsafe { take_gstring((self.bundle_ref_get_origin)(bundle.as_ptr())) },
        };
        unsafe { g_object_unref(bundle.as_ptr().cast::<GObject>()) };
        Ok(info)
    }
}

struct OwnedPtrArray(NonNull<GPtrArray>);

impl OwnedPtrArray {
    fn from_raw(ptr: *mut GPtrArray) -> Option<Self> {
        NonNull::new(ptr).map(Self)
    }

    fn as_slice(&self) -> &[gpointer] {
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
        unsafe { glib::ffi::g_ptr_array_unref(self.0.as_ptr()) };
    }
}

struct OwnedRemote(NonNull<FlatpakRemote>);

impl Drop for OwnedRemote {
    fn drop(&mut self) {
        unsafe { g_object_unref(self.0.as_ptr().cast::<GObject>()) };
    }
}

pub struct Installation {
    api: &'static FlatpakApi,
    raw: NonNull<FlatpakInstallation>,
}

impl Drop for Installation {
    fn drop(&mut self) {
        unsafe { g_object_unref(self.raw.as_ptr().cast::<GObject>()) };
    }
}

impl Installation {
    pub fn open_user(api: &'static FlatpakApi) -> Result<Self, glib::Error> {
        let mut err = ptr::null_mut();
        let raw = unsafe { (api.installation_new_user)(ptr::null_mut(), &raw mut err) };
        take_gobject_result(raw, err).map(|ptr| Self { api, raw: ptr })
    }

    pub fn open_system(api: &'static FlatpakApi) -> Result<Self, glib::Error> {
        let mut err = ptr::null_mut();
        let raw = unsafe { (api.installation_new_system)(ptr::null_mut(), &raw mut err) };
        take_gobject_result(raw, err).map(|ptr| Self { api, raw: ptr })
    }

    pub fn list_unused_ref_names(
        &self,
        cancellable: Option<&gio::Cancellable>,
    ) -> Result<Vec<String>, glib::Error> {
        let mut err = ptr::null_mut();
        let arr_ptr = unsafe {
            (self.api.installation_list_unused_refs)(
                self.raw.as_ptr(),
                ptr::null(),
                cancellable_ptr(cancellable),
                &raw mut err,
            )
        };
        let arr = take_ptr_array(arr_ptr, err)?;
        let mut names = Vec::with_capacity(arr.as_slice().len());
        for &elem in arr.as_slice() {
            if let Some(ref_name) =
                unsafe { take_gstring((self.api.ref_format_ref)(elem.cast::<FlatpakRef>())) }
            {
                names.push(ref_name);
            }
        }
        Ok(names)
    }

    pub fn list_installed_refs(&self) -> Result<Vec<InstalledRefInfo>, glib::Error> {
        let mut err = ptr::null_mut();
        let arr_ptr = unsafe {
            (self.api.installation_list_installed_refs)(
                self.raw.as_ptr(),
                ptr::null_mut(),
                &raw mut err,
            )
        };
        let arr = take_ptr_array(arr_ptr, err)?;
        let mut items = Vec::with_capacity(arr.as_slice().len());
        for &elem in arr.as_slice() {
            if let Some(info) = self.read_installed_ref(elem.cast::<FlatpakInstalledRef>()) {
                items.push(info);
            }
        }
        Ok(items)
    }

    fn read_installed_ref(&self, item: *mut FlatpakInstalledRef) -> Option<InstalledRefInfo> {
        let base = item.cast::<FlatpakRef>();
        let ref_name = unsafe { take_gstring((self.api.ref_format_ref)(base)) }?;
        let kind = RefKind::from_raw(unsafe { (self.api.ref_get_kind)(base) });
        let metadata_ini = (kind == RefKind::App)
            .then(|| self.load_metadata_text(item))
            .flatten();
        Some(InstalledRefInfo {
            ref_name,
            name: unsafe { peek_gstring((self.api.ref_get_name)(base)) }.unwrap_or_default(),
            branch: unsafe { peek_gstring((self.api.ref_get_branch)(base)) }.unwrap_or_default(),
            origin: unsafe { peek_gstring((self.api.installed_ref_get_origin)(item)) }
                .unwrap_or_default(),
            kind,
            installed_size: unsafe { (self.api.installed_ref_get_installed_size)(item) },
            appdata_name: unsafe { peek_gstring((self.api.installed_ref_get_appdata_name)(item)) },
            appdata_summary: unsafe {
                peek_gstring((self.api.installed_ref_get_appdata_summary)(item))
            },
            appdata_version: unsafe {
                peek_gstring((self.api.installed_ref_get_appdata_version)(item))
            },
            eol: unsafe { peek_gstring((self.api.installed_ref_get_eol)(item)) },
            metadata_ini,
        })
    }

    fn load_metadata_text(&self, item: *mut FlatpakInstalledRef) -> Option<String> {
        let mut err = ptr::null_mut();
        let bytes_ptr =
            unsafe { (self.api.installed_ref_load_metadata)(item, ptr::null_mut(), &raw mut err) };
        if !err.is_null() {
            unsafe { glib::ffi::g_error_free(err) };
            return None;
        }
        if bytes_ptr.is_null() {
            return None;
        }
        let bytes = unsafe { glib::Bytes::from_glib_full(bytes_ptr) };
        String::from_utf8(bytes.to_vec()).ok()
    }

    pub fn list_remotes(&self) -> Result<Vec<RemoteInfo>, glib::Error> {
        let mut err = ptr::null_mut();
        let arr_ptr = unsafe {
            (self.api.installation_list_remotes)(self.raw.as_ptr(), ptr::null_mut(), &raw mut err)
        };
        let arr = take_ptr_array(arr_ptr, err)?;
        let mut remotes = Vec::with_capacity(arr.as_slice().len());
        for &elem in arr.as_slice() {
            let remote = elem.cast::<FlatpakRemote>();
            let Some(id) = (unsafe { peek_gstring((self.api.remote_get_name)(remote)) }) else {
                continue;
            };
            remotes.push(RemoteInfo {
                id,
                title: unsafe { take_gstring((self.api.remote_get_title)(remote)) },
                url: unsafe { take_gstring((self.api.remote_get_url)(remote)) },
                comment: unsafe { take_gstring((self.api.remote_get_comment)(remote)) },
                description: unsafe { take_gstring((self.api.remote_get_description)(remote)) },
                disabled: unsafe { (self.api.remote_get_disabled)(remote) != GFALSE },
            });
        }
        Ok(remotes)
    }

    pub fn list_refs_for_update(&self) -> Result<Vec<UpdateRefInfo>, glib::Error> {
        let mut err = ptr::null_mut();
        let arr_ptr = unsafe {
            (self.api.installation_list_installed_refs_for_update)(
                self.raw.as_ptr(),
                ptr::null_mut(),
                &raw mut err,
            )
        };
        let arr = take_ptr_array(arr_ptr, err)?;
        let mut items = Vec::with_capacity(arr.as_slice().len());
        for &elem in arr.as_slice() {
            let item = elem.cast::<FlatpakInstalledRef>();
            let base = elem.cast::<FlatpakRef>();
            let Some(ref_name) = (unsafe { take_gstring((self.api.ref_format_ref)(base)) }) else {
                continue;
            };
            items.push(UpdateRefInfo {
                ref_name,
                name: unsafe { peek_gstring((self.api.ref_get_name)(base)) }.unwrap_or_default(),
                arch: unsafe { peek_gstring((self.api.ref_get_arch)(base)) },
                branch: unsafe { peek_gstring((self.api.ref_get_branch)(base)) }
                    .unwrap_or_default(),
                origin: unsafe { peek_gstring((self.api.installed_ref_get_origin)(item)) }
                    .unwrap_or_default(),
                kind: RefKind::from_raw(unsafe { (self.api.ref_get_kind)(base) }),
                appdata_name: unsafe {
                    peek_gstring((self.api.installed_ref_get_appdata_name)(item))
                },
                appdata_summary: unsafe {
                    peek_gstring((self.api.installed_ref_get_appdata_summary)(item))
                },
                appdata_version: unsafe {
                    peek_gstring((self.api.installed_ref_get_appdata_version)(item))
                },
                latest_commit: unsafe {
                    peek_gstring((self.api.installed_ref_get_latest_commit)(item))
                },
            });
        }
        Ok(items)
    }

    pub fn fetch_remote_download_size(
        &self,
        remote: &str,
        kind: RefKind,
        name: &str,
        arch: Option<&str>,
        branch: Option<&str>,
    ) -> Option<u64> {
        let c_remote = CString::new(remote).ok()?;
        let c_name = CString::new(name).ok()?;
        let c_arch = arch.and_then(|val| CString::new(val).ok());
        let c_branch = branch.and_then(|val| CString::new(val).ok());
        let mut err = ptr::null_mut();
        let ptr = unsafe {
            (self.api.installation_fetch_remote_ref_sync)(
                self.raw.as_ptr(),
                c_remote.as_ptr(),
                kind.to_raw(),
                c_name.as_ptr(),
                c_arch.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
                c_branch.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
                ptr::null_mut(),
                &raw mut err,
            )
        };
        if !err.is_null() {
            unsafe { glib::ffi::g_error_free(err) };
            return None;
        }
        let remote_ref = NonNull::new(ptr)?;
        let size = unsafe { (self.api.remote_ref_get_download_size)(remote_ref.as_ptr()) };
        unsafe { g_object_unref(remote_ref.as_ptr().cast::<GObject>()) };
        Some(size)
    }

    pub fn update_appstream(&self, remote_name: &str) -> Result<(), glib::Error> {
        let c_remote = to_cstring(remote_name)?;
        let mut err = ptr::null_mut();
        let ok = unsafe {
            (self.api.installation_update_appstream_full_sync)(
                self.raw.as_ptr(),
                c_remote.as_ptr(),
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                &raw mut err,
            )
        };
        check_gboolean(ok, err)
    }

    pub fn toggle_remote(&self, name: &str, enabled: bool) -> Result<(), glib::Error> {
        let c_name = to_cstring(name)?;
        let mut err = ptr::null_mut();
        let remote_ptr = unsafe {
            (self.api.installation_get_remote_by_name)(
                self.raw.as_ptr(),
                c_name.as_ptr(),
                ptr::null_mut(),
                &raw mut err,
            )
        };
        let remote = OwnedRemote(take_gobject_result(remote_ptr, err)?);
        unsafe {
            (self.api.remote_set_disabled)(remote.0.as_ptr(), gbool(!enabled));
        }
        let mut mod_err = ptr::null_mut();
        let ok = unsafe {
            (self.api.installation_modify_remote)(
                self.raw.as_ptr(),
                remote.0.as_ptr(),
                ptr::null_mut(),
                &raw mut mod_err,
            )
        };
        check_gboolean(ok, mod_err)
    }

    pub fn add_remote_url(&self, name: &str, url: &str) -> Result<(), glib::Error> {
        let c_name = to_cstring(name)?;
        let c_url = to_cstring(url)?;
        let raw = unsafe { (self.api.remote_new)(c_name.as_ptr()) };
        let remote = OwnedRemote(
            NonNull::new(raw)
                .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::Failed, "remote_new failed"))?,
        );
        unsafe {
            (self.api.remote_set_url)(remote.0.as_ptr(), c_url.as_ptr());
            (self.api.remote_set_title)(remote.0.as_ptr(), c_name.as_ptr());
        }
        self.add_remote_handle(&remote)
    }

    pub fn add_remote_bytes(&self, name: &str, data: Vec<u8>) -> Result<(), glib::Error> {
        let c_name = to_cstring(name)?;
        let bytes = glib::Bytes::from_owned(data);
        let mut err = ptr::null_mut();
        let raw = unsafe {
            (self.api.remote_new_from_file)(c_name.as_ptr(), bytes.to_glib_none().0, &raw mut err)
        };
        let remote = OwnedRemote(take_gobject_result(raw, err)?);
        self.add_remote_handle(&remote)
    }

    fn add_remote_handle(&self, remote: &OwnedRemote) -> Result<(), glib::Error> {
        let mut err = ptr::null_mut();
        let ok = unsafe {
            (self.api.installation_add_remote)(
                self.raw.as_ptr(),
                remote.0.as_ptr(),
                GTRUE,
                ptr::null_mut(),
                &raw mut err,
            )
        };
        check_gboolean(ok, err)
    }

    pub fn remove_remote(&self, name: &str) -> Result<(), glib::Error> {
        let c_name = to_cstring(name)?;
        let mut err = ptr::null_mut();
        let ok = unsafe {
            (self.api.installation_remove_remote)(
                self.raw.as_ptr(),
                c_name.as_ptr(),
                ptr::null_mut(),
                &raw mut err,
            )
        };
        check_gboolean(ok, err)
    }
}

pub struct Transaction {
    api: &'static FlatpakApi,
    raw: NonNull<FlatpakTransaction>,
}

impl Drop for Transaction {
    fn drop(&mut self) {
        unsafe { g_object_unref(self.raw.as_ptr().cast::<GObject>()) };
    }
}

impl Transaction {
    pub fn for_installation(
        inst: &Installation,
        cancellable: Option<&gio::Cancellable>,
    ) -> Result<Self, glib::Error> {
        let mut err = ptr::null_mut();
        let raw = unsafe {
            (inst.api.transaction_new_for_installation)(
                inst.raw.as_ptr(),
                cancellable_ptr(cancellable),
                &raw mut err,
            )
        };
        take_gobject_result(raw, err).map(|ptr| Self {
            api: inst.api,
            raw: ptr,
        })
    }

    pub fn add_default_dependency_sources(&self) {
        unsafe { (self.api.transaction_add_default_dependency_sources)(self.raw.as_ptr()) };
    }

    pub fn is_empty(&self) -> bool {
        unsafe { (self.api.transaction_is_empty)(self.raw.as_ptr()) != GFALSE }
    }

    pub fn add_install(&self, remote: &str, ref_name: &str) -> Result<(), glib::Error> {
        let c_remote = to_cstring(remote)?;
        let c_ref = to_cstring(ref_name)?;
        let empty_subpaths: [*const c_char; 1] = [ptr::null()];
        let mut err = ptr::null_mut();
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
        let ok = unsafe {
            (self.api.transaction_add_uninstall)(self.raw.as_ptr(), c_ref.as_ptr(), &raw mut err)
        };
        check_gboolean(ok, err)
    }

    pub fn add_update(&self, ref_name: &str) -> Result<(), glib::Error> {
        let c_ref = to_cstring(ref_name)?;
        let empty_subpaths: [*const c_char; 1] = [ptr::null()];
        let mut err = ptr::null_mut();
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

        let error_data = Box::into_raw(Box::new(hooks.continue_on_error));
        connect_signal(
            obj,
            c"operation-error",
            op_error_trampoline as *const (),
            error_data.cast::<c_void>(),
            drop_boxed::<bool>,
        );
    }

    pub fn run(&self, cancellable: Option<&gio::Cancellable>) -> Result<(), glib::Error> {
        let mut err = ptr::null_mut();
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

fn connect_signal(
    obj: *mut GObject,
    signal: &CStr,
    handler: *const (),
    data: gpointer,
    destroy: unsafe extern "C" fn(gpointer, *mut GClosure),
) {
    unsafe {
        let callback: unsafe extern "C" fn() = std::mem::transmute(handler);
        g_signal_connect_data(
            obj.cast(),
            signal.as_ptr(),
            Some(callback),
            data,
            Some(destroy),
            0,
        );
    }
}

unsafe extern "C" fn drop_boxed<T>(data: gpointer, _closure: *mut GClosure) {
    if !data.is_null() {
        drop(unsafe { Box::from_raw(data.cast::<T>()) });
    }
}

unsafe extern "C" fn unref_gobject(ptr: gpointer) {
    if !ptr.is_null() {
        unsafe { g_object_unref(ptr.cast::<GObject>()) };
    }
}

unsafe extern "C" fn ready_trampoline(tx: *mut FlatpakTransaction, data: gpointer) -> gboolean {
    let _ = catch_unwind(|| {
        let state = unsafe { &*data.cast::<ReadyData>() };
        let list = unsafe { (state.api.transaction_get_operations)(tx) };
        let mut count = 0_usize;
        let mut cursor = list;
        while !cursor.is_null() {
            count += 1;
            cursor = unsafe { (*cursor).next };
        }
        if !list.is_null() {
            unsafe { glib::ffi::g_list_free_full(list, Some(unref_gobject)) };
        }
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
        let state = unsafe { &*data.cast::<NewOpData>() };
        unsafe {
            (state.api.progress_set_update_frequency)(progress, state.update_interval_ms);
        }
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
        let state = unsafe { &*data.cast::<ProgressChangedData>() };
        let pct = unsafe { (state.api.progress_get_progress)(progress) };
        let estimating = unsafe { (state.api.progress_get_is_estimating)(progress) != GFALSE };
        let status = unsafe { take_gstring((state.api.progress_get_status)(progress)) };
        (state.on_progress)(ProgressSnapshot {
            progress: pct,
            estimating,
            status,
        });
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
        let cb = unsafe { &*data.cast::<Arc<dyn Fn() + Send + Sync>>() };
        cb();
    });
}

unsafe extern "C" fn op_error_trampoline(
    _tx: *mut FlatpakTransaction,
    _op: *mut FlatpakTransactionOperation,
    error: *const GError,
    _details: c_int,
    data: gpointer,
) -> gboolean {
    let cont = catch_unwind(|| {
        if !error.is_null() {
            let msg = unsafe { peek_gstring((*error).message) }.unwrap_or_default();
            tracing::warn!("flatpak transaction operation error: {msg}");
        }
        unsafe { *data.cast::<bool>() }
    })
    .unwrap_or(false);
    gbool(cont)
}

fn cancellable_ptr(cancellable: Option<&gio::Cancellable>) -> *mut GCancellable {
    cancellable.map_or(ptr::null_mut(), |item| item.to_glib_none().0)
}

fn gbool(value: bool) -> gboolean {
    if value { GTRUE } else { GFALSE }
}

fn to_cstring(value: &str) -> Result<CString, glib::Error> {
    CString::new(value)
        .map_err(|_| glib::Error::new(gio::IOErrorEnum::InvalidArgument, "interior NUL byte"))
}

fn take_gobject_result<T>(ptr: *mut T, err: *mut GError) -> Result<NonNull<T>, glib::Error> {
    if !err.is_null() {
        return Err(unsafe { glib::Error::from_glib_full(err) });
    }
    NonNull::new(ptr).ok_or_else(|| glib::Error::new(gio::IOErrorEnum::Failed, "null return"))
}

fn take_ptr_array(ptr: *mut GPtrArray, err: *mut GError) -> Result<OwnedPtrArray, glib::Error> {
    if !err.is_null() {
        return Err(unsafe { glib::Error::from_glib_full(err) });
    }
    OwnedPtrArray::from_raw(ptr)
        .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::Failed, "null pointer array"))
}

fn check_gboolean(ok: gboolean, err: *mut GError) -> Result<(), glib::Error> {
    if !err.is_null() {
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

unsafe fn peek_gstring(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    Some(
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned(),
    )
}

unsafe fn take_gstring(ptr: *mut c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned();
    unsafe { glib::ffi::g_free(ptr.cast::<c_void>()) };
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_shared_library_cleanly() {
        let err = FlatpakApi::load_named("libflatpak-nonexistent.so.99")
            .err()
            .expect("missing library should return Err");
        assert!(err.contains("libflatpak-nonexistent.so.99"));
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
}
