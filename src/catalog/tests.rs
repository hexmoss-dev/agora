use super::*;

fn sample_record(id: &str, flatpak: bool) -> AppStreamRecord {
    AppStreamRecord {
        id: AppId::normalized(id),
        aliases: Vec::new(),
        name: "Demo".to_owned(),
        summary: "Demo app".to_owned(),
        description_markup: "<p>Demo</p>".to_owned(),
        developer: Some("Author".to_owned()),
        license: Some("MIT".to_owned()),
        age_rating: None,
        categories: vec![Category::Utilities],
        icon: IconSource::Themed("demo".to_owned()),
        screenshots: Vec::new(),
        releases: vec![ReleaseNote {
            version: "2.0".to_owned(),
            date: None,
            description_markup: None,
        }],
        links: AppLinks::default(),
        launchable_desktop_id: Some("org.example.Demo.desktop".to_owned()),
        flatpak_bundle: flatpak.then(|| FlatpakBundleRef {
            ref_name: "app/org.example.Demo/x86_64/stable".to_owned(),
            remote: "flathub".to_owned(),
            branch: Some("stable".to_owned()),
        }),
        native_pkgnames: if flatpak {
            Vec::new()
        } else {
            vec!["demo".to_owned()]
        },
        inferred_pkgnames: Vec::new(),
        origin_name: if flatpak {
            "flathub".to_owned()
        } else {
            "fedora".to_owned()
        },
        scope: FlatpakScope::User,
        verified: flatpak,
        verified_website: None,
        eol_date: None,
    }
}

#[test]
fn merges_flatpak_and_native_records_under_canonical_id() {
    let records = vec![
        sample_record("org.example.Demo.desktop", false),
        sample_record("org.example.Demo", true),
    ];
    let mut native = HashMap::new();
    native.insert(
        "demo".to_owned(),
        NativePackageState {
            package_name: "demo".to_owned(),
            version: "1.9".to_owned(),
            repo: "fedora".to_owned(),
            installed: true,
            size_bytes: Some(1_000_000),
        },
    );
    let merged = merge_catalog(records, &[], &[], &native, true, true);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].origins.len(), 2);
    assert!(merged[0].is_installed());
    assert!(merged[0].has_source(SourceKind::Flatpak));
    assert!(merged[0].has_source(SourceKind::Native));
}

#[test]
fn omits_native_origins_when_native_backend_is_unavailable() {
    let records = vec![sample_record("org.example.Demo", false)];
    let merged = merge_catalog(records, &[], &[], &HashMap::new(), false, true);
    assert_eq!(merged.len(), 0);
}

#[test]
fn omits_flatpak_origins_when_flatpak_backend_is_unavailable() {
    let records = vec![
        sample_record("org.example.Demo", true),
        sample_record("org.example.NativeOnly", false),
    ];
    let merged = merge_catalog(records, &[], &[], &HashMap::new(), true, false);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].id.as_str(), "org.example.NativeOnly");
    assert!(merged[0].has_source(SourceKind::Native));
    assert!(!merged[0].has_source(SourceKind::Flatpak));
}

#[test]
fn deduplicates_legacy_aliases_case_variants_and_multi_repo_native_origins() {
    let mut legacy = sample_record("inkscape.desktop", false);
    legacy.name = "Inkscape".to_owned();
    legacy.native_pkgnames = vec!["inkscape".to_owned()];
    legacy.origin_name = "fedora".to_owned();

    let mut modern = sample_record("org.inkscape.Inkscape", false);
    modern.name = "Inkscape".to_owned();
    modern.aliases = vec![AppId::normalized("inkscape.desktop")];
    modern.native_pkgnames = vec!["inkscape".to_owned()];
    modern.origin_name = "updates".to_owned();

    let mut case_variant = sample_record("org.inkscape.inkscape", false);
    case_variant.name = "Inkscape".to_owned();
    case_variant.native_pkgnames = vec!["inkscape".to_owned()];
    case_variant.origin_name = "updates-testing".to_owned();

    let merged = merge_catalog(
        vec![legacy, modern, case_variant],
        &[],
        &[],
        &HashMap::new(),
        true,
        false,
    );
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].id.as_str(), "org.inkscape.Inkscape");
    assert_eq!(merged[0].origins.len(), 1);
}

#[test]
fn keeps_distinct_apps_in_same_native_package_separate() {
    let mut writer = sample_record("org.libreoffice.Writer", false);
    writer.name = "LibreOffice Writer".to_owned();
    writer.native_pkgnames = vec!["libreoffice-core".to_owned()];
    writer.launchable_desktop_id = Some("libreoffice-writer.desktop".to_owned());

    let mut calc = sample_record("org.libreoffice.Calc", false);
    calc.name = "LibreOffice Calc".to_owned();
    calc.native_pkgnames = vec!["libreoffice-core".to_owned()];
    calc.launchable_desktop_id = Some("libreoffice-calc.desktop".to_owned());

    let merged = merge_catalog(vec![writer, calc], &[], &[], &HashMap::new(), true, false);
    assert_eq!(merged.len(), 2);
}

#[test]
fn resolves_generic_flatpak_origin_and_matches_installed_metainfo_apps() {
    let mut fp = sample_record("org.example.Game", true);
    fp.scope = FlatpakScope::System;
    if let Some(bundle) = fp.flatpak_bundle.as_mut() {
        bundle.remote = "flatpak".to_owned();
    }

    let mut metainfo = sample_record("org.hexmoss.Spiral", false);
    metainfo.name = "Spiral".to_owned();
    metainfo.native_pkgnames.clear();
    metainfo.inferred_pkgnames = vec!["spiral".to_owned()];
    metainfo.origin_name = "os".to_owned();

    let mut native = HashMap::new();
    native.insert(
        "spiral".to_owned(),
        NativePackageState {
            package_name: "spiral".to_owned(),
            version: "0.25.1".to_owned(),
            repo: "copr:copr.fedorainfracloud.org:sachesi:meridian".to_owned(),
            installed: true,
            size_bytes: None,
        },
    );
    let remotes = vec![(FlatpakScope::System, "flathub".to_owned())];
    let merged = merge_catalog(vec![fp, metainfo], &[], &remotes, &native, true, true);
    assert_eq!(merged.len(), 2);

    let game = merged
        .iter()
        .find(|a| a.id.as_str() == "org.example.Game")
        .expect("flatpak game");
    assert!(matches!(
        &game.origins[0].key,
        OriginKey::Flatpak { remote, .. } if remote == "flathub"
    ));

    let spiral = merged
        .iter()
        .find(|a| a.id.as_str() == "org.hexmoss.Spiral")
        .expect("metainfo app matched");
    assert!(spiral.is_installed());
    assert_eq!(
        spiral.origins[0].display_label,
        tr!("origin-native-repo", repo = "COPR (sachesi/meridian)")
    );
}

#[test]
fn reconciles_installed_state_in_place_without_remaking_catalog() {
    let records = vec![
        sample_record("org.example.Demo", false),
        sample_record("org.example.Demo", true),
    ];
    let mut apps = merge_catalog(records, &[], &[], &HashMap::new(), true, true);
    assert!(!apps[0].is_installed());

    let mut native = HashMap::new();
    native.insert(
        "demo".to_owned(),
        NativePackageState {
            package_name: "demo".to_owned(),
            version: "2.1".to_owned(),
            repo: "fedora".to_owned(),
            installed: true,
            size_bytes: None,
        },
    );
    let fp = vec![FlatpakInstalledState {
        app_id: AppId("org.example.Demo".to_owned()),
        name: "Demo".to_owned(),
        summary: String::new(),
        scope: FlatpakScope::User,
        remote: "flathub".to_owned(),
        ref_name: "app/org.example.Demo/x86_64/stable".to_owned(),
        branch: "stable".to_owned(),
        version: Some("2.0".to_owned()),
        installed_size: 5000,
        eol: None,
        permissions: None,
    }];
    reconcile_installed_state(&mut apps, &fp, &native, true);
    assert!(apps[0].origins.iter().all(|o| o.installed));

    reconcile_installed_state(&mut apps, &[], &HashMap::new(), true);
    assert!(!apps[0].is_installed());
}

#[test]
fn canonical_first_record_registers_aliases_for_orphan_flatpaks_and_reconciles_native_metadata() {
    let mut native_rec = sample_record("org.example.Demo", false);
    native_rec.aliases = vec![AppId::normalized("legacy-demo.desktop")];
    native_rec.origin_name = "os".to_owned();

    let orphan_fp = vec![FlatpakInstalledState {
        app_id: AppId("legacy-demo".to_owned()),
        name: "Demo".to_owned(),
        summary: String::new(),
        scope: FlatpakScope::User,
        remote: "flathub".to_owned(),
        ref_name: "app/legacy-demo/x86_64/stable".to_owned(),
        branch: "stable".to_owned(),
        version: Some("2.0".to_owned()),
        installed_size: 4_000,
        eol: None,
        permissions: None,
    }];
    let mut apps = merge_catalog(
        vec![native_rec],
        &orphan_fp,
        &[],
        &HashMap::new(),
        true,
        true,
    );
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].origins.len(), 2);

    let mut native = HashMap::new();
    native.insert(
        "demo".to_owned(),
        NativePackageState {
            package_name: "demo".to_owned(),
            version: "2.1".to_owned(),
            repo: "copr:copr.fedorainfracloud.org:sachesi:meridian".to_owned(),
            installed: true,
            size_bytes: Some(250_000),
        },
    );
    reconcile_installed_state(&mut apps, &orphan_fp, &native, true);

    let native_origin = apps[0]
        .origins
        .iter()
        .find(|origin| matches!(origin.key, OriginKey::Native { .. }))
        .expect("native origin");
    assert!(native_origin.installed);
    assert_eq!(native_origin.installed_version.as_deref(), Some("2.1"));
    assert_eq!(native_origin.installed_size, Some(250_000));
    assert_eq!(
        native_origin.display_label,
        tr!("origin-native-repo", repo = "COPR (sachesi/meridian)")
    );
    assert!(matches!(
        &native_origin.key,
        OriginKey::Native { repo, .. }
            if repo == "copr:copr.fedorainfracloud.org:sachesi:meridian"
    ));
}

#[test]
fn reconcile_installed_state_merges_case_insensitive_flatpak_and_deduplicates_orphans() {
    let mut apps = merge_catalog(
        vec![sample_record("org.example.Demo", false)],
        &[],
        &[],
        &HashMap::new(),
        true,
        true,
    );
    let installed_fp = vec![
        FlatpakInstalledState {
            app_id: AppId("ORG.EXAMPLE.DEMO".to_owned()),
            name: "Demo".to_owned(),
            summary: String::new(),
            scope: FlatpakScope::User,
            remote: "flathub".to_owned(),
            ref_name: "app/org.example.Demo/x86_64/stable".to_owned(),
            branch: "stable".to_owned(),
            version: Some("3.0".to_owned()),
            installed_size: 2048,
            eol: None,
            permissions: None,
        },
        FlatpakInstalledState {
            app_id: AppId("org.example.Orphan".to_owned()),
            name: "Orphan".to_owned(),
            summary: String::new(),
            scope: FlatpakScope::User,
            remote: "flathub".to_owned(),
            ref_name: "app/org.example.Orphan/x86_64/stable".to_owned(),
            branch: "stable".to_owned(),
            version: Some("1.0".to_owned()),
            installed_size: 1024,
            eol: None,
            permissions: None,
        },
        FlatpakInstalledState {
            app_id: AppId("org.example.orphan".to_owned()),
            name: "Orphan".to_owned(),
            summary: String::new(),
            scope: FlatpakScope::System,
            remote: "flathub".to_owned(),
            ref_name: "app/org.example.orphan/x86_64/stable".to_owned(),
            branch: "stable".to_owned(),
            version: Some("1.0".to_owned()),
            installed_size: 1024,
            eol: None,
            permissions: None,
        },
    ];
    reconcile_installed_state(&mut apps, &installed_fp, &HashMap::new(), true);
    assert_eq!(apps.len(), 2);
    let demo = apps
        .iter()
        .find(|entry| entry.id.as_str() == "org.example.Demo")
        .expect("demo merged");
    assert_eq!(demo.origins.len(), 2);
    assert!(demo.is_installed());
    let orphan = apps
        .iter()
        .find(|entry| entry.id.as_str() == "org.example.Orphan")
        .expect("orphan appended once");
    assert_eq!(orphan.origins.len(), 2);
}
