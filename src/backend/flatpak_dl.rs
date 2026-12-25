#![expect(
    unsafe_code,
    reason = "Installation delegates to libflatpak C entry points loaded in ffi"
)]

mod ffi;
#[cfg(test)]
mod tests;
mod transaction;

use std::{
    ffi::{CString, c_int},
    ptr::{self, NonNull},
    sync::Arc,
};

use libappstream::{
    gio,
    glib::{
        self,
        ffi::GFALSE,
        translate::{FromGlibPtrFull, ToGlibPtr},
    },
};

pub use ffi::{FlatpakApi, FlatpakLoadError, api};
pub use transaction::Transaction;

use ffi::{
    FlatpakInstallation, FlatpakInstalledRef, FlatpakRef, FlatpakRemote, OwnedGObject,
    cancellable_ptr, check_gboolean, gbool, peek_gstring, read_borrowed_gbytes_utf8,
    take_gobject_result, take_gstring, take_ptr_array, to_cstring,
};

use crate::model::BackendAvailability;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind {
    App,
    Runtime,
    Other,
}

impl RefKind {
    const fn from_raw(value: c_int) -> Self {
        match value {
            0 => Self::App,
            1 => Self::Runtime,
            _ => Self::Other,
        }
    }

    const fn to_raw(self) -> c_int {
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
    pub on_operation_error: Arc<dyn Fn(String) + Send + Sync>,
    pub continue_on_error: bool,
}

pub fn availability() -> BackendAvailability {
    match api() {
        Ok(_) => BackendAvailability::Available,
        Err(err) => BackendAvailability::Unavailable(err.to_string()),
    }
}

pub struct Installation {
    api: &'static FlatpakApi,
    raw: OwnedGObject<FlatpakInstallation>,
}

impl Installation {
    pub fn open_user(api: &'static FlatpakApi) -> Result<Self, glib::Error> {
        let mut err = ptr::null_mut();
        // SAFETY: err is a valid out-pointer; flatpak_installation_new_user accepts a null cancellable.
        let raw = unsafe { (api.installation_new_user)(ptr::null_mut(), &raw mut err) };
        take_gobject_result(raw, err).map(|ptr| Self {
            api,
            raw: OwnedGObject(ptr),
        })
    }

    pub fn open_system(api: &'static FlatpakApi) -> Result<Self, glib::Error> {
        let mut err = ptr::null_mut();
        // SAFETY: err is a valid out-pointer; flatpak_installation_new_system accepts a null cancellable.
        let raw = unsafe { (api.installation_new_system)(ptr::null_mut(), &raw mut err) };
        take_gobject_result(raw, err).map(|ptr| Self {
            api,
            raw: OwnedGObject(ptr),
        })
    }

    pub fn list_unused_ref_names(
        &self,
        cancellable: Option<&gio::Cancellable>,
    ) -> Result<Vec<String>, glib::Error> {
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakInstallation; cancellable_ptr borrows cancellable for this call.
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
            // SAFETY: Each element of the returned GPtrArray is a FlatpakInstalledRef (a FlatpakRef subtype) alive for arr's lifetime.
            let formatted =
                unsafe { take_gstring((self.api.ref_format_ref)(elem.cast::<FlatpakRef>())) };
            if let Some(ref_name) = formatted {
                names.push(ref_name);
            }
        }
        Ok(names)
    }

    pub fn list_installed_refs(&self) -> Result<Vec<InstalledRefInfo>, glib::Error> {
        self.list_installed_refs_inner(true)
    }

    pub fn list_installed_refs_light(&self) -> Result<Vec<InstalledRefInfo>, glib::Error> {
        self.list_installed_refs_inner(false)
    }

    pub fn load_installed_metadata_for_ref(&self, target_ref: &str) -> Option<String> {
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakInstallation and err is a valid out-pointer.
        let arr_ptr = unsafe {
            (self.api.installation_list_installed_refs)(
                self.raw.as_ptr(),
                ptr::null_mut(),
                &raw mut err,
            )
        };
        let arr = take_ptr_array(arr_ptr, err).ok()?;
        for &elem in arr.as_slice() {
            let item = elem.cast::<FlatpakInstalledRef>();
            let base = item.cast::<FlatpakRef>();
            // SAFETY: item is a valid FlatpakInstalledRef element alive while arr is in scope.
            let Some(ref_name) = (unsafe { take_gstring((self.api.ref_format_ref)(base)) }) else {
                continue;
            };
            if ref_name == target_ref {
                return self.load_metadata_text(item);
            }
        }
        None
    }

    fn list_installed_refs_inner(
        &self,
        load_metadata: bool,
    ) -> Result<Vec<InstalledRefInfo>, glib::Error> {
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakInstallation and err is a valid out-pointer.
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
            if let Some(info) =
                self.read_installed_ref(elem.cast::<FlatpakInstalledRef>(), load_metadata)
            {
                items.push(info);
            }
        }
        Ok(items)
    }

    fn read_installed_ref(
        &self,
        item: *mut FlatpakInstalledRef,
        load_metadata: bool,
    ) -> Option<InstalledRefInfo> {
        let base = item.cast::<FlatpakRef>();
        // SAFETY: item is a valid FlatpakInstalledRef (a FlatpakRef subtype) borrowed from the owning GPtrArray.
        let (ref_name, kind) = unsafe {
            let ref_name = take_gstring((self.api.ref_format_ref)(base))?;
            let kind = RefKind::from_raw((self.api.ref_get_kind)(base));
            (ref_name, kind)
        };
        let metadata_ini = (load_metadata && kind == RefKind::App)
            .then(|| self.load_metadata_text(item))
            .flatten();
        // SAFETY: item and base remain valid for the duration of these libflatpak getters; borrowed C strings are copied immediately.
        let info = unsafe {
            InstalledRefInfo {
                ref_name,
                name: peek_gstring((self.api.ref_get_name)(base)).unwrap_or_default(),
                branch: peek_gstring((self.api.ref_get_branch)(base)).unwrap_or_default(),
                origin: peek_gstring((self.api.installed_ref_get_origin)(item)).unwrap_or_default(),
                kind,
                installed_size: (self.api.installed_ref_get_installed_size)(item),
                appdata_name: peek_gstring((self.api.installed_ref_get_appdata_name)(item)),
                appdata_summary: peek_gstring((self.api.installed_ref_get_appdata_summary)(item)),
                appdata_version: peek_gstring((self.api.installed_ref_get_appdata_version)(item)),
                eol: peek_gstring((self.api.installed_ref_get_eol)(item)),
                metadata_ini,
            }
        };
        Some(info)
    }

    fn load_metadata_text(&self, item: *mut FlatpakInstalledRef) -> Option<String> {
        let mut err = ptr::null_mut();
        // SAFETY: item is a valid FlatpakInstalledRef and err is a valid out-pointer.
        let bytes_ptr =
            unsafe { (self.api.installed_ref_load_metadata)(item, ptr::null_mut(), &raw mut err) };
        if !err.is_null() {
            // SAFETY: err is non-null and owned by this caller from the failing libflatpak call.
            unsafe { glib::ffi::g_error_free(err) };
            return None;
        }
        if bytes_ptr.is_null() {
            return None;
        }
        // SAFETY: bytes_ptr is a non-null owned GBytes returned by installed_ref_load_metadata.
        let bytes = unsafe { glib::Bytes::from_glib_full(bytes_ptr) };
        String::from_utf8(bytes.to_vec()).ok()
    }

    pub fn list_remotes(&self) -> Result<Vec<RemoteInfo>, glib::Error> {
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakInstallation and err is a valid out-pointer.
        let arr_ptr = unsafe {
            (self.api.installation_list_remotes)(self.raw.as_ptr(), ptr::null_mut(), &raw mut err)
        };
        let arr = take_ptr_array(arr_ptr, err)?;
        let mut remotes = Vec::with_capacity(arr.as_slice().len());
        for &elem in arr.as_slice() {
            let remote = elem.cast::<FlatpakRemote>();
            // SAFETY: remote is a valid FlatpakRemote element alive while arr is in scope.
            let info = unsafe {
                let id = peek_gstring((self.api.remote_get_name)(remote));
                id.map(|id| RemoteInfo {
                    id,
                    title: take_gstring((self.api.remote_get_title)(remote)),
                    url: take_gstring((self.api.remote_get_url)(remote)),
                    comment: take_gstring((self.api.remote_get_comment)(remote)),
                    description: take_gstring((self.api.remote_get_description)(remote)),
                    disabled: (self.api.remote_get_disabled)(remote) != GFALSE,
                })
            };
            if let Some(info) = info {
                remotes.push(info);
            }
        }
        Ok(remotes)
    }

    pub fn list_refs_for_update(&self) -> Result<Vec<UpdateRefInfo>, glib::Error> {
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakInstallation and err is a valid out-pointer.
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
            // SAFETY: item is a valid FlatpakInstalledRef (a FlatpakRef subtype) alive while arr is in scope.
            let entry = unsafe {
                take_gstring((self.api.ref_format_ref)(base)).map(|ref_name| UpdateRefInfo {
                    ref_name,
                    name: peek_gstring((self.api.ref_get_name)(base)).unwrap_or_default(),
                    arch: peek_gstring((self.api.ref_get_arch)(base)),
                    branch: peek_gstring((self.api.ref_get_branch)(base)).unwrap_or_default(),
                    origin: peek_gstring((self.api.installed_ref_get_origin)(item))
                        .unwrap_or_default(),
                    kind: RefKind::from_raw((self.api.ref_get_kind)(base)),
                    appdata_name: peek_gstring((self.api.installed_ref_get_appdata_name)(item)),
                    appdata_summary: peek_gstring((self.api.installed_ref_get_appdata_summary)(
                        item,
                    )),
                    appdata_version: peek_gstring((self.api.installed_ref_get_appdata_version)(
                        item,
                    )),
                    latest_commit: peek_gstring((self.api.installed_ref_get_latest_commit)(item)),
                })
            };
            if let Some(entry) = entry {
                items.push(entry);
            }
        }
        Ok(items)
    }

    fn fetch_remote_ref(
        &self,
        remote: &str,
        kind: RefKind,
        name: &str,
        arch: Option<&str>,
        branch: Option<&str>,
    ) -> Option<OwnedGObject<ffi::FlatpakRemoteRef>> {
        let c_remote = CString::new(remote).ok()?;
        let c_name = CString::new(name).ok()?;
        let c_arch = arch.and_then(|val| CString::new(val).ok());
        let c_branch = branch.and_then(|val| CString::new(val).ok());
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakInstallation; all CString buffers stay alive for this call and err is a valid out-pointer.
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
            // SAFETY: err is non-null and owned by this caller from the failing libflatpak call.
            unsafe { glib::ffi::g_error_free(err) };
            return None;
        }
        NonNull::new(ptr).map(OwnedGObject)
    }

    pub fn fetch_remote_download_size(
        &self,
        remote: &str,
        kind: RefKind,
        name: &str,
        arch: Option<&str>,
        branch: Option<&str>,
    ) -> Option<u64> {
        let remote_ref = self.fetch_remote_ref(remote, kind, name, arch, branch)?;
        // SAFETY: remote_ref holds a valid FlatpakRemoteRef.
        let size = unsafe { (self.api.remote_ref_get_download_size)(remote_ref.as_ptr()) };
        Some(size)
    }

    pub fn fetch_remote_metadata(
        &self,
        remote: &str,
        kind: RefKind,
        name: &str,
        arch: Option<&str>,
        branch: Option<&str>,
    ) -> Option<String> {
        let remote_ref = self.fetch_remote_ref(remote, kind, name, arch, branch)?;
        // SAFETY: remote_ref holds a valid FlatpakRemoteRef; the returned GBytes pointer is borrowed while remote_ref stays alive.
        unsafe {
            let bytes_ptr = (self.api.remote_ref_get_metadata)(remote_ref.as_ptr());
            read_borrowed_gbytes_utf8(bytes_ptr)
        }
    }

    pub fn update_appstream(&self, remote_name: &str) -> Result<(), glib::Error> {
        let c_remote = to_cstring(remote_name)?;
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakInstallation; c_remote stays alive for this call and err is a valid out-pointer.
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
        // SAFETY: self.raw is a valid FlatpakInstallation; c_name stays alive for this call and err is a valid out-pointer.
        let remote_ptr = unsafe {
            (self.api.installation_get_remote_by_name)(
                self.raw.as_ptr(),
                c_name.as_ptr(),
                ptr::null_mut(),
                &raw mut err,
            )
        };
        let remote = OwnedGObject(take_gobject_result(remote_ptr, err)?);
        // SAFETY: remote holds a valid FlatpakRemote.
        unsafe {
            (self.api.remote_set_disabled)(remote.as_ptr(), gbool(!enabled));
        }
        let mut mod_err = ptr::null_mut();
        // SAFETY: self.raw and remote are valid libflatpak handles and mod_err is a valid out-pointer.
        let ok = unsafe {
            (self.api.installation_modify_remote)(
                self.raw.as_ptr(),
                remote.as_ptr(),
                ptr::null_mut(),
                &raw mut mod_err,
            )
        };
        check_gboolean(ok, mod_err)
    }

    pub fn add_remote_url(&self, name: &str, url: &str) -> Result<(), glib::Error> {
        let c_name = to_cstring(name)?;
        let c_url = to_cstring(url)?;
        // SAFETY: c_name is a valid NUL-terminated C string.
        let raw = unsafe { (self.api.remote_new)(c_name.as_ptr()) };
        let remote = OwnedGObject(
            NonNull::new(raw)
                .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::Failed, "remote_new failed"))?,
        );
        // SAFETY: remote holds a valid FlatpakRemote and c_url/c_name stay alive for both calls.
        unsafe {
            (self.api.remote_set_url)(remote.as_ptr(), c_url.as_ptr());
            (self.api.remote_set_title)(remote.as_ptr(), c_name.as_ptr());
        }
        self.add_remote_handle(&remote)
    }

    pub fn add_remote_bytes(&self, name: &str, data: Vec<u8>) -> Result<(), glib::Error> {
        let c_name = to_cstring(name)?;
        let bytes = glib::Bytes::from_owned(data);
        let mut err = ptr::null_mut();
        // SAFETY: c_name and bytes stay alive for this call and err is a valid out-pointer.
        let raw = unsafe {
            (self.api.remote_new_from_file)(c_name.as_ptr(), bytes.to_glib_none().0, &raw mut err)
        };
        let remote = OwnedGObject(take_gobject_result(raw, err)?);
        self.add_remote_handle(&remote)
    }

    fn add_remote_handle(&self, remote: &OwnedGObject<FlatpakRemote>) -> Result<(), glib::Error> {
        let mut err = ptr::null_mut();
        // SAFETY: self.raw and remote are valid libflatpak handles and err is a valid out-pointer.
        let ok = unsafe {
            (self.api.installation_add_remote)(
                self.raw.as_ptr(),
                remote.as_ptr(),
                GFALSE,
                ptr::null_mut(),
                &raw mut err,
            )
        };
        check_gboolean(ok, err)
    }

    pub fn remove_remote(&self, name: &str) -> Result<(), glib::Error> {
        let c_name = to_cstring(name)?;
        let mut err = ptr::null_mut();
        // SAFETY: self.raw is a valid FlatpakInstallation; c_name stays alive for this call and err is a valid out-pointer.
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
