#![expect(
    unsafe_code,
    reason = "Installation delegates to libflatpak C entry points loaded in ffi"
)]

mod ffi;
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
        ffi::{GFALSE, GTRUE},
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
        let raw = unsafe { (api.installation_new_user)(ptr::null_mut(), &raw mut err) };
        take_gobject_result(raw, err).map(|ptr| Self {
            api,
            raw: OwnedGObject(ptr),
        })
    }

    pub fn open_system(api: &'static FlatpakApi) -> Result<Self, glib::Error> {
        let mut err = ptr::null_mut();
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
        self.list_installed_refs_inner(true)
    }

    pub fn list_installed_refs_light(&self) -> Result<Vec<InstalledRefInfo>, glib::Error> {
        self.list_installed_refs_inner(false)
    }

    pub fn load_installed_metadata_for_ref(&self, target_ref: &str) -> Option<String> {
        let mut err = ptr::null_mut();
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
        let ref_name = unsafe { take_gstring((self.api.ref_format_ref)(base)) }?;
        let kind = RefKind::from_raw(unsafe { (self.api.ref_get_kind)(base) });
        let metadata_ini = (load_metadata && kind == RefKind::App)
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
        Some(unsafe { (self.api.remote_ref_get_download_size)(remote_ref.as_ptr()) })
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
        let bytes_ptr = unsafe { (self.api.remote_ref_get_metadata)(remote_ref.as_ptr()) };
        unsafe { read_borrowed_gbytes_utf8(bytes_ptr) }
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
        let remote = OwnedGObject(take_gobject_result(remote_ptr, err)?);
        unsafe {
            (self.api.remote_set_disabled)(remote.as_ptr(), gbool(!enabled));
        }
        let mut mod_err = ptr::null_mut();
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
        let raw = unsafe { (self.api.remote_new)(c_name.as_ptr()) };
        let remote = OwnedGObject(
            NonNull::new(raw)
                .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::Failed, "remote_new failed"))?,
        );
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
        let raw = unsafe {
            (self.api.remote_new_from_file)(c_name.as_ptr(), bytes.to_glib_none().0, &raw mut err)
        };
        let remote = OwnedGObject(take_gobject_result(raw, err)?);
        self.add_remote_handle(&remote)
    }

    fn add_remote_handle(&self, remote: &OwnedGObject<FlatpakRemote>) -> Result<(), glib::Error> {
        let mut err = ptr::null_mut();
        let ok = unsafe {
            (self.api.installation_add_remote)(
                self.raw.as_ptr(),
                remote.as_ptr(),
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

#[cfg(test)]
mod tests {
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
}
