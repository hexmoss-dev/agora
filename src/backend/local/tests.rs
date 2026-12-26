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
    assert!(!ref_info.signed);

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

#[test]
fn rejects_fifo_descriptor_and_package_without_blocking() {
    let err = crate::state_file::tests::run_on_fifo("descriptor.flatpakref", |path| {
        read_bounded_descriptor(&path)
    })
    .expect_err("FIFO descriptor must be rejected");
    assert!(matches!(err, BackendError::InvalidInput(_)));

    let pkg_err =
        crate::state_file::tests::run_on_fifo("package.rpm", |path| inspect_local_file(&path))
            .expect_err("FIFO package must be rejected");
    assert!(matches!(pkg_err, BackendError::InvalidInput(_)));
}
