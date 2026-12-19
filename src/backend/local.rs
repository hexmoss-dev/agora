use std::{
    fs::{self, File},
    io::Read,
    path::Path,
};

use meridian_desktop::KeyFile;

use crate::{
    backend::flatpak_dl,
    catalog::media::MAX_DESCRIPTOR_BYTES,
    model::{BackendError, LocalFileKind, LocalPackageInfo},
    tr,
};

pub fn inspect_local_file(path: &Path) -> Result<LocalPackageInfo, BackendError> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("flatpakref") => inspect_flatpakref(path),
        Some("flatpakrepo") => inspect_flatpakrepo(path),
        Some("flatpak") => inspect_flatpak_bundle(path),
        Some("rpm") => inspect_native_package(path, LocalFileKind::Rpm),
        Some("deb") => inspect_native_package(path, LocalFileKind::Deb),
        _ => {
            let meta = fs::metadata(path).map_err(|err| {
                BackendError::InvalidInput(format!("Cannot open {}: {err}", path.display()))
            })?;
            if !meta.is_file() {
                return Err(BackendError::InvalidInput(format!(
                    "{} is not a regular file",
                    path.display()
                )));
            }
            Err(BackendError::InvalidInput(format!(
                "Unsupported software file: {}",
                path.display()
            )))
        }
    }
}

pub fn read_bounded_descriptor(path: &Path) -> Result<Vec<u8>, BackendError> {
    let file = File::open(path).map_err(|err| {
        BackendError::InvalidInput(format!("Cannot open {}: {err}", path.display()))
    })?;
    let meta = file.metadata().map_err(|err| {
        BackendError::InvalidInput(format!("Cannot open {}: {err}", path.display()))
    })?;
    if !meta.is_file() {
        return Err(BackendError::InvalidInput(format!(
            "{} is not a regular file",
            path.display()
        )));
    }
    let mut buf = Vec::new();
    file.take(MAX_DESCRIPTOR_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|err| {
            BackendError::InvalidInput(format!("Cannot read {}: {err}", path.display()))
        })?;
    if buf.len() as u64 > MAX_DESCRIPTOR_BYTES {
        return Err(BackendError::InvalidInput(format!(
            "Descriptor file {} exceeds 1 MB limit",
            path.display()
        )));
    }
    Ok(buf)
}

pub fn validate_remote_name(name: &str) -> Result<String, BackendError> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('.')
        || trimmed.contains("..")
        || !trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    {
        return Err(BackendError::InvalidInput(tr!("remote-name-invalid")));
    }
    Ok(trimmed.to_owned())
}

pub fn derive_remote_id(path: &Path, title: &str) -> Result<String, BackendError> {
    if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str())
        && let Ok(valid) = validate_remote_name(stem)
    {
        return Ok(valid);
    }
    let slug: String = title
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = slug.trim_matches(|ch| ch == '-' || ch == '.');
    validate_remote_name(trimmed)
}

fn inspect_flatpakref(path: &Path) -> Result<LocalPackageInfo, BackendError> {
    let raw = read_bounded_descriptor(path)?;
    let size_bytes = raw.len() as u64;
    let text = String::from_utf8(raw).map_err(|_| {
        BackendError::InvalidInput(format!("{} is not valid UTF-8", path.display()))
    })?;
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

fn inspect_flatpakrepo(path: &Path) -> Result<LocalPackageInfo, BackendError> {
    let raw = read_bounded_descriptor(path)?;
    let size_bytes = raw.len() as u64;
    let text = String::from_utf8(raw).map_err(|_| {
        BackendError::InvalidInput(format!("{} is not valid UTF-8", path.display()))
    })?;
    let keyfile = KeyFile::parse(&text);
    let remote_url = trimmed_key(&keyfile, "Flatpak Repo", "Url")
        .ok_or_else(|| BackendError::InvalidInput("Missing Url in [Flatpak Repo]".to_owned()))?;
    let title =
        trimmed_key(&keyfile, "Flatpak Repo", "Title").unwrap_or_else(|| file_stem_name(path));
    let remote_id = derive_remote_id(path, &title)?;
    let signed = keyfile
        .raw("Flatpak Repo", "GPGKey", None)
        .is_some_and(|val| !val.trim().is_empty());

    Ok(LocalPackageInfo {
        path: path.to_path_buf(),
        kind: LocalFileKind::FlatpakRepo,
        name: title,
        id: Some(remote_id),
        version: None,
        summary: trimmed_key(&keyfile, "Flatpak Repo", "Comment")
            .or_else(|| trimmed_key(&keyfile, "Flatpak Repo", "Description")),
        remote_url: Some(remote_url),
        signed,
        size_bytes,
    })
}

fn inspect_flatpak_bundle(path: &Path) -> Result<LocalPackageInfo, BackendError> {
    let size_bytes = regular_file_size(path)?;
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
            .map(|origin| tr!("local-bundle-origin", origin = origin.as_str())),
        remote_url: bundle.origin,
        signed: false,
        size_bytes,
    })
}

fn inspect_native_package(
    path: &Path,
    kind: LocalFileKind,
) -> Result<LocalPackageInfo, BackendError> {
    let size_bytes = regular_file_size(path)?;
    Ok(LocalPackageInfo {
        path: path.to_path_buf(),
        kind,
        name: file_stem_name(path),
        id: None,
        version: None,
        summary: None,
        remote_url: None,
        signed: false,
        size_bytes,
    })
}

fn regular_file_size(path: &Path) -> Result<u64, BackendError> {
    let file = File::open(path).map_err(|err| {
        BackendError::InvalidInput(format!("Cannot open {}: {err}", path.display()))
    })?;
    let meta = file.metadata().map_err(|err| {
        BackendError::InvalidInput(format!("Cannot open {}: {err}", path.display()))
    })?;
    if !meta.is_file() {
        return Err(BackendError::InvalidInput(format!(
            "{} is not a regular file",
            path.display()
        )));
    }
    Ok(meta.len())
}

fn trimmed_key(keyfile: &KeyFile, group: &str, key: &str) -> Option<String> {
    keyfile
        .string(group, key)
        .map(|val| val.trim().to_owned())
        .filter(|val| !val.is_empty())
}

fn file_stem_name(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .map_or_else(|| tr!("local-package-fallback"), str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flatpakref_and_flatpakrepo_descriptors() {
        let dir = tempfile::tempdir().expect("tempdir");
        let ref_path = dir.path().join("demo.flatpakref");
        fs::write(
            &ref_path,
            "[Flatpak Ref]\nTitle=Demo App\nName=org.example.Demo\nBranch=stable\nUrl=https://dl.flathub.org/repo/\nGPGKey=mQEN\n",
        )
        .expect("write flatpakref");
        let ref_info = inspect_local_file(&ref_path).expect("inspect flatpakref");
        assert_eq!(ref_info.kind, LocalFileKind::FlatpakRef);
        assert_eq!(ref_info.name, "Demo App");
        assert_eq!(ref_info.id.as_deref(), Some("org.example.Demo"));
        assert!(ref_info.signed);

        let repo_path = dir.path().join("flathub.flatpakrepo");
        fs::write(
            &repo_path,
            "[Flatpak Repo]\nTitle=../../Weird Title!\nUrl=https://dl.flathub.org/repo/\nComment=Central Flatpak apps\n",
        )
        .expect("write flatpakrepo");
        let repo_info = inspect_local_file(&repo_path).expect("inspect flatpakrepo");
        assert_eq!(repo_info.kind, LocalFileKind::FlatpakRepo);
        assert_eq!(repo_info.name, "../../Weird Title!");
        assert_eq!(repo_info.id.as_deref(), Some("flathub"));
        assert!(!repo_info.signed);
    }

    #[test]
    fn rejects_oversized_descriptor_unsupported_extension_and_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(inspect_local_file(dir.path()).is_err());
        let txt = dir.path().join("notes.txt");
        fs::write(&txt, "hello").expect("write txt");
        assert!(inspect_local_file(&txt).is_err());

        let big = dir.path().join("huge.flatpakrepo");
        fs::write(&big, vec![b'a'; (MAX_DESCRIPTOR_BYTES as usize) + 16]).expect("write big");
        assert!(inspect_local_file(&big).is_err());

        assert!(validate_remote_name("flathub").is_ok());
        assert!(validate_remote_name("../evil").is_err());
        assert!(validate_remote_name("bad name").is_err());
        assert!(validate_remote_name(".hidden").is_err());
    }
}
