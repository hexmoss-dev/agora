use std::collections::HashMap;

use crate::{
    catalog::{self, AppStreamRecord, FlatpakBundleRef, FlatpakInstalledState, NativePackageState},
    model::{AppId, AppLinks, Category, FlatpakScope, IconSource, OriginKey, ReleaseNote},
};

use super::{reconcile_cold_preview, split_cold_preview_records};

fn sample_record(id: &str, name: &str, flatpak: bool, pkg: Option<&str>) -> AppStreamRecord {
    AppStreamRecord {
        id: AppId::normalized(id),
        aliases: Vec::new(),
        name: name.to_owned(),
        summary: format!("{name} summary"),
        description_markup: format!("<p>{name}</p>"),
        developer: Some("Author".to_owned()),
        license: Some("MIT".to_owned()),
        age_rating: None,
        categories: vec![Category::Utilities],
        icon: IconSource::Themed(name.to_ascii_lowercase()),
        screenshots: Vec::new(),
        releases: vec![ReleaseNote {
            version: "2.0".to_owned(),
            date: None,
            description_markup: None,
        }],
        links: AppLinks::default(),
        launchable_desktop_id: Some(format!("{id}.desktop")),
        flatpak_bundle: flatpak.then(|| FlatpakBundleRef {
            ref_name: format!("app/{id}/x86_64/stable"),
            remote: "flathub".to_owned(),
            branch: Some("stable".to_owned()),
        }),
        native_pkgnames: pkg.map(|name| vec![name.to_owned()]).unwrap_or_default(),
        inferred_pkgnames: Vec::new(),
        origin_name: if flatpak {
            "flathub".to_owned()
        } else {
            "os".to_owned()
        },
        scope: FlatpakScope::User,
        verified: flatpak,
        verified_website: None,
        eol_date: None,
    }
}

fn fixture_records() -> Vec<AppStreamRecord> {
    let dual_native = sample_record("org.example.Dual", "Dual", false, Some("dual"));
    let dual_flatpak = sample_record("org.example.Dual", "Dual", true, None);
    let native_only = sample_record(
        "org.example.NativeOnly",
        "NativeOnly",
        false,
        Some("native-only"),
    );
    let flatpak_only = sample_record("org.example.FlatpakOnly", "FlatpakOnly", true, None);
    let mut inferred = sample_record("org.hexmoss.Spiral", "Spiral", false, None);
    inferred.inferred_pkgnames = vec!["spiral".to_owned()];
    vec![
        dual_native,
        dual_flatpak,
        native_only,
        flatpak_only,
        inferred,
    ]
}

#[test]
fn cold_preview_reconciliation_matches_direct_merge_when_packagekit_succeeds() {
    let fp_installed = vec![FlatpakInstalledState {
        app_id: AppId("org.example.FlatpakOnly".to_owned()),
        name: "FlatpakOnly".to_owned(),
        summary: String::new(),
        scope: FlatpakScope::User,
        remote: "flathub".to_owned(),
        ref_name: "app/org.example.FlatpakOnly/x86_64/stable".to_owned(),
        branch: "stable".to_owned(),
        version: Some("2.0".to_owned()),
        installed_size: 9_000,
        eol: None,
        permissions: None,
    }];
    let fp_remotes = vec![(FlatpakScope::User, "flathub".to_owned())];
    let mut native_installed = HashMap::new();
    native_installed.insert(
        "dual".to_owned(),
        NativePackageState {
            package_name: "dual".to_owned(),
            version: "2.0".to_owned(),
            repo: "fedora".to_owned(),
            installed: true,
            size_bytes: Some(1_200_000),
        },
    );
    native_installed.insert(
        "spiral".to_owned(),
        NativePackageState {
            package_name: "spiral".to_owned(),
            version: "2.0".to_owned(),
            repo: "copr:copr.fedorainfracloud.org:sachesi:meridian".to_owned(),
            installed: true,
            size_bytes: Some(800_000),
        },
    );

    let direct = catalog::merge_catalog(
        fixture_records(),
        &fp_installed,
        &fp_remotes,
        &native_installed,
        true,
        true,
    );

    let (preview_records, deferred_inferred) = split_cold_preview_records(fixture_records());
    assert_eq!(preview_records.len(), 4);
    assert_eq!(deferred_inferred.len(), 1);
    let preview = catalog::merge_catalog(
        preview_records,
        &fp_installed,
        &fp_remotes,
        &HashMap::new(),
        true,
        true,
    );
    let reconciled = reconcile_cold_preview(
        preview,
        deferred_inferred,
        &fp_installed,
        &native_installed,
        true,
        true,
    );

    assert_eq!(reconciled, direct);
}

#[test]
fn cold_preview_reconciliation_strips_native_origins_when_packagekit_is_unavailable() {
    let fp_remotes = vec![(FlatpakScope::User, "flathub".to_owned())];
    let direct = catalog::merge_catalog(
        fixture_records(),
        &[],
        &fp_remotes,
        &HashMap::new(),
        false,
        true,
    );

    let (preview_records, deferred_inferred) = split_cold_preview_records(fixture_records());
    let preview = catalog::merge_catalog(
        preview_records,
        &[],
        &fp_remotes,
        &HashMap::new(),
        true,
        true,
    );
    let reconciled = reconcile_cold_preview(
        preview,
        deferred_inferred,
        &[],
        &HashMap::new(),
        false,
        true,
    );

    assert_eq!(reconciled.len(), direct.len());
    for (got, want) in reconciled.iter().zip(&direct) {
        assert_eq!(got.id, want.id);
        assert_eq!(got.origins, want.origins);
        assert!(
            got.origins
                .iter()
                .all(|origin| !matches!(origin.key, OriginKey::Native { .. }))
        );
    }
}
