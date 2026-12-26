use super::*;

#[test]
fn round_trips_catalog_cache_and_rejects_corrupt_bytes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("catalog-v1.bin");
    let app = Arc::new(AppEntry {
        id: AppId("org.example.Fast".to_owned()),
        name: "Fast App".to_owned(),
        summary: "Loads immediately".to_owned(),
        description_markup: "<p>Cached</p>".to_owned(),
        developer: Some("Example".to_owned()),
        license: Some("MIT".to_owned()),
        age_rating: Some("All Ages".to_owned()),
        categories: vec![Category::Utilities, Category::Develop],
        icon: IconSource::Themed("fast".to_owned()),
        screenshots: vec![Screenshot {
            caption: Some("Main".to_owned()),
            thumbnail_url: Some("https://example.org/thumb.png".to_owned()),
            full_url: "https://example.org/full.png".to_owned(),
            cached_thumbnail: None,
            cached_full: None,
            is_default: true,
            load_failed: false,
        }],
        releases: vec![ReleaseNote {
            version: "1.2.3".to_owned(),
            date: Some("2026-12-01".to_owned()),
            description_markup: Some("<p>Faster</p>".to_owned()),
        }],
        links: AppLinks {
            homepage: Some("https://example.org".to_owned()),
            bugtracker: None,
            donation: None,
            vcs_browser: None,
        },
        launchable_desktop_id: Some("org.example.Fast.desktop".to_owned()),
        origins: vec![OriginInfo {
            key: OriginKey::Flatpak {
                scope: FlatpakScope::User,
                remote: "flathub".to_owned(),
                ref_name: "app/org.example.Fast/x86_64/stable".to_owned(),
            },
            display_label: "Flatpak (Flathub · User)".to_owned(),
            installed: true,
            installed_version: Some("1.2.3".to_owned()),
            available_version: Some("1.2.3".to_owned()),
            download_size: None,
            installed_size: Some(42_000),
            branch: Some("stable".to_owned()),
            eol_message: None,
            verified: true,
            verified_website: Some("example.org".to_owned()),
            permissions: None,
        }],
        featured: true,
    });
    let cache = DiskCatalogCache {
        locale: "en_US".to_owned(),
        appstream_fingerprint: 12345,
        native_available: true,
        flatpak_available: true,
        apps: vec![app],
        runtimes: vec![RuntimeEntry {
            id: "org.freedesktop.Platform".to_owned(),
            name: "Platform".to_owned(),
            version: "25.08".to_owned(),
            branch: "25.08".to_owned(),
            remote: "flathub".to_owned(),
            scope: FlatpakScope::User,
            installed_size: 1000,
            is_addon: false,
            unused: true,
        }],
        repos: vec![RepoSource {
            id: "flathub".to_owned(),
            title: "Flathub".to_owned(),
            url: Some("https://dl.flathub.org/repo/".to_owned()),
            description: None,
            enabled: true,
            kind: RepoKind::Flatpak(FlatpakScope::User),
        }],
        last_checked_epoch: Some(1_765_900_000),
    };

    save_disk_cache(&path, &cache).expect("save cache");
    let loaded = load_disk_cache(&path).expect("load cache");
    assert_eq!(loaded, cache);

    assert!(decode_cache(b"BADMAGIC").is_none());
    let mut truncated = fs::read(&path).expect("read cache");
    truncated.truncate(20);
    assert!(decode_cache(&truncated).is_none());
}

#[test]
fn fingerprint_changes_when_directory_contents_change() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = vec![dir.path().to_path_buf()];
    let before = fingerprint_paths(&paths);
    fs::write(dir.path().join("catalog.xml"), "<components/>").expect("write file");
    let after = fingerprint_paths(&paths);
    assert_ne!(before, after);
}

#[test]
fn load_disk_cache_rejects_fifo_without_blocking() {
    let loaded =
        crate::state_file::tests::run_on_fifo("catalog-v1.bin", |path| load_disk_cache(&path));
    assert!(loaded.is_none());
}
