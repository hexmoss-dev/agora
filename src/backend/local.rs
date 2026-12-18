use std::{fs, path::Path};

use meridian_desktop::KeyFile;

use crate::{
    backend::flatpak_dl,
    model::{BackendError, LocalFileKind, LocalPackageInfo},
};

const MAX_DESCRIPTOR_BYTES: u64 = 1024 * 1024;

pub fn inspect_local_file(path: &Path) -> Result<LocalPackageInfo, BackendError> {
    let meta = fs::metadata(path).map_err(|err| {
        BackendError::InvalidInput(format!("Cannot open {}: {err}", path.display()))
    })?;
    if !meta.is_file() {
        return Err(BackendError::InvalidInput(format!(
            "{} is not a regular file",
            path.display()
        )));
    }
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("flatpakref") => inspect_flatpakref(path, meta.len()),
        Some("flatpakrepo") => inspect_flatpakrepo(path, meta.len()),
        Some("flatpak") => inspect_flatpak_bundle(path, meta.len()),
        Some("rpm") => Ok(inspect_native_package(path, LocalFileKind::Rpm, meta.len())),
        Some("deb") => Ok(inspect_native_package(path, LocalFileKind::Deb, meta.len())),
        _ => Err(BackendError::InvalidInput(format!(
            "Unsupported software file: {}",
            path.display()
        ))),
    }
}

fn inspect_flatpakref(path: &Path, size_bytes: u64) -> Result<LocalPackageInfo, BackendError> {
    let text = read_bounded_text(path, size_bytes)?;
    let keyfile = KeyFile::parse(&text);
    let id = trimmed_key(&keyfile, "Flatpak Ref", "Name")
        .ok_or_else(|| BackendError::InvalidInput("Missing Name in [Flatpak Ref]".to_owned()))?;
    let title = trimmed_key(&keyfile, "Flatpak Ref", "Title").unwrap_or_else(|| id.clone());
    let remote_url = trimmed_key(&keyfile, "Flatpak Ref", "Url");
    let branch = trimmed_key(&keyfile, "Flatpak Ref", "Branch");
    let signed = keyfile
        .raw("Flatpak Ref", "GPGKey", None)
        .is_some_and(|val| !val.trim().is_empty());

    Ok(LocalPackageInfo {
        path: path.to_path_buf(),
        kind: LocalFileKind::FlatpakRef,
        name: title,
        id: Some(id),
        version: branch,
        summary: trimmed_key(&keyfile, "Flatpak Ref", "Comment"),
        remote_url,
        signed,
        size_bytes,
    })
}

fn inspect_flatpakrepo(path: &Path, size_bytes: u64) -> Result<LocalPackageInfo, BackendError> {
    let text = read_bounded_text(path, size_bytes)?;
    let keyfile = KeyFile::parse(&text);
    let remote_url = trimmed_key(&keyfile, "Flatpak Repo", "Url")
        .ok_or_else(|| BackendError::InvalidInput("Missing Url in [Flatpak Repo]".to_owned()))?;
    let title =
        trimmed_key(&keyfile, "Flatpak Repo", "Title").unwrap_or_else(|| file_stem_name(path));
    let signed = keyfile
        .raw("Flatpak Repo", "GPGKey", None)
        .is_some_and(|val| !val.trim().is_empty());

    Ok(LocalPackageInfo {
        path: path.to_path_buf(),
        kind: LocalFileKind::FlatpakRepo,
        name: title,
        id: None,
        version: None,
        summary: trimmed_key(&keyfile, "Flatpak Repo", "Comment")
            .or_else(|| trimmed_key(&keyfile, "Flatpak Repo", "Description")),
        remote_url: Some(remote_url),
        signed,
        size_bytes,
    })
}

fn inspect_flatpak_bundle(path: &Path, size_bytes: u64) -> Result<LocalPackageInfo, BackendError> {
    let Ok(api) = flatpak_dl::api() else {
        return Ok(LocalPackageInfo {
            path: path.to_path_buf(),
            kind: LocalFileKind::FlatpakBundle,
            name: file_stem_name(path),
            id: None,
            version: None,
            summary: None,
            remote_url: None,
            signed: false,
            size_bytes,
        });
    };
    let bundle = api
        .inspect_bundle(path)
        .map_err(|err| BackendError::InvalidInput(format!("Invalid Flatpak bundle: {err}")))?;
    let name = bundle.name.clone().unwrap_or_else(|| file_stem_name(path));
    Ok(LocalPackageInfo {
        path: path.to_path_buf(),
        kind: LocalFileKind::FlatpakBundle,
        name,
        id: bundle.name,
        version: bundle.branch,
        summary: bundle
            .origin
            .as_ref()
            .map(|origin| format!("Origin: {origin}")),
        remote_url: bundle.origin,
        signed: false,
        size_bytes,
    })
}

fn inspect_native_package(path: &Path, kind: LocalFileKind, size_bytes: u64) -> LocalPackageInfo {
    LocalPackageInfo {
        path: path.to_path_buf(),
        kind,
        name: file_stem_name(path),
        id: None,
        version: None,
        summary: None,
        remote_url: None,
        signed: false,
        size_bytes,
    }
}

fn trimmed_key(keyfile: &KeyFile, group: &str, key: &str) -> Option<String> {
    keyfile
        .string(group, key)
        .map(|val| val.trim().to_owned())
        .filter(|val| !val.is_empty())
}

fn read_bounded_text(path: &Path, size_bytes: u64) -> Result<String, BackendError> {
    if size_bytes > MAX_DESCRIPTOR_BYTES {
        return Err(BackendError::InvalidInput(format!(
            "Descriptor file {} exceeds 1 MB limit",
            path.display()
        )));
    }
    fs::read_to_string(path)
        .map_err(|err| BackendError::InvalidInput(format!("Cannot read {}: {err}", path.display())))
}

fn file_stem_name(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("Package")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flatpakref_and_flatpakrepo_descriptors() {
        let dir = tempfile::tempdir().unwrap();
        let ref_path = dir.path().join("demo.flatpakref");
        fs::write(
            &ref_path,
            "[Flatpak Ref]\nTitle=Demo App\nName=org.example.Demo\nBranch=stable\nUrl=https://dl.flathub.org/repo/\nGPGKey=mQEN\n",
        )
        .unwrap();
        let ref_info = inspect_local_file(&ref_path).unwrap();
        assert_eq!(ref_info.kind, LocalFileKind::FlatpakRef);
        assert_eq!(ref_info.name, "Demo App");
        assert_eq!(ref_info.id.as_deref(), Some("org.example.Demo"));
        assert!(ref_info.signed);

        let repo_path = dir.path().join("flathub.flatpakrepo");
        fs::write(
            &repo_path,
            "[Flatpak Repo]\nTitle=Flathub\nUrl=https://dl.flathub.org/repo/\nComment=Central Flatpak apps\n",
        )
        .unwrap();
        let repo_info = inspect_local_file(&repo_path).unwrap();
        assert_eq!(repo_info.kind, LocalFileKind::FlatpakRepo);
        assert_eq!(repo_info.name, "Flathub");
        assert!(!repo_info.signed);
    }

    #[test]
    fn rejects_unsupported_extension_and_directory() {
        let dir = tempfile::tempdir().unwrap();
        assert!(inspect_local_file(dir.path()).is_err());
        let txt = dir.path().join("notes.txt");
        fs::write(&txt, "hello").unwrap();
        assert!(inspect_local_file(&txt).is_err());
    }
}
