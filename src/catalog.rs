pub mod appstream;
pub mod media;

use std::collections::HashMap;

use crate::model::{
    AppEntry, AppId, AppLinks, Category, FlatpakScope, IconSource, OriginInfo, OriginKey,
    PermissionItem, ReleaseNote, Screenshot, SourceKind,
};

#[derive(Debug, Clone)]
pub struct AppStreamRecord {
    pub id: AppId,
    pub name: String,
    pub summary: String,
    pub description_markup: String,
    pub developer: Option<String>,
    pub license: Option<String>,
    pub age_rating: Option<String>,
    pub categories: Vec<Category>,
    pub icon: IconSource,
    pub screenshots: Vec<Screenshot>,
    pub releases: Vec<ReleaseNote>,
    pub links: AppLinks,
    pub launchable_desktop_id: Option<String>,
    pub flatpak_bundle: Option<FlatpakBundleRef>,
    pub native_pkgnames: Vec<String>,
    pub origin_name: String,
    pub scope: FlatpakScope,
    pub verified: bool,
    pub verified_website: Option<String>,
    pub eol_date: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FlatpakBundleRef {
    pub ref_name: String,
    pub remote: String,
    pub branch: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FlatpakInstalledState {
    pub app_id: AppId,
    pub name: String,
    pub summary: String,
    pub scope: FlatpakScope,
    pub remote: String,
    pub ref_name: String,
    pub branch: String,
    pub version: Option<String>,
    pub installed_size: u64,
    pub eol: Option<String>,
    pub permissions: Vec<PermissionItem>,
}

#[derive(Debug, Clone)]
pub struct NativePackageState {
    pub package_name: String,
    pub version: String,
    pub repo: String,
    pub installed: bool,
    pub size_bytes: Option<u64>,
}

pub fn merge_catalog<S: std::hash::BuildHasher>(
    records: Vec<AppStreamRecord>,
    flatpak_installed: &[FlatpakInstalledState],
    native_installed: &HashMap<String, NativePackageState, S>,
    native_available: bool,
    flatpak_available: bool,
) -> Vec<AppEntry> {
    let fp_by_ref: HashMap<(FlatpakScope, &str), &FlatpakInstalledState> = flatpak_installed
        .iter()
        .map(|item| ((item.scope, item.ref_name.as_str()), item))
        .collect();
    let mut by_id: HashMap<AppId, AppEntry> = HashMap::new();

    for record in records {
        let origins = build_origins_for_record(
            &record,
            &fp_by_ref,
            native_installed,
            native_available,
            flatpak_available,
        );
        if origins.is_empty() {
            continue;
        }
        merge_record_into(&mut by_id, record, origins);
    }

    if flatpak_available {
        append_orphan_installed_flatpaks(&mut by_id, flatpak_installed);
    }

    let mut entries: Vec<AppEntry> = by_id.into_values().collect();
    mark_featured(&mut entries);
    entries.sort_by_key(|entry| entry.name.to_lowercase());
    entries
}

fn build_origins_for_record<S: std::hash::BuildHasher>(
    record: &AppStreamRecord,
    fp_by_ref: &HashMap<(FlatpakScope, &str), &FlatpakInstalledState>,
    native_installed: &HashMap<String, NativePackageState, S>,
    native_available: bool,
    flatpak_available: bool,
) -> Vec<OriginInfo> {
    let mut origins = Vec::new();

    if flatpak_available && let Some(bundle) = &record.flatpak_bundle {
        let installed = fp_by_ref
            .get(&(record.scope, bundle.ref_name.as_str()))
            .copied();
        let remote_title = humanize_remote(&bundle.remote);
        let scope_label = match record.scope {
            FlatpakScope::User => "User",
            FlatpakScope::System => "System",
        };
        origins.push(OriginInfo {
            key: OriginKey::Flatpak {
                scope: record.scope,
                remote: bundle.remote.clone(),
                ref_name: bundle.ref_name.clone(),
            },
            display_label: format!("Flatpak ({remote_title} · {scope_label})"),
            installed: installed.is_some(),
            installed_version: installed.and_then(|item| item.version.clone()),
            available_version: record
                .releases
                .first()
                .map(|release| release.version.clone())
                .or_else(|| installed.and_then(|item| item.version.clone())),
            download_size: None,
            installed_size: installed.map(|item| item.installed_size),
            branch: bundle.branch.clone(),
            eol_message: installed
                .and_then(|item| item.eol.clone())
                .or_else(|| record.eol_date.clone()),
            verified: record.verified,
            verified_website: record.verified_website.clone(),
            permissions: installed
                .map(|item| item.permissions.clone())
                .unwrap_or_default(),
        });
    } else if native_available && let Some(pkg_name) = record.native_pkgnames.first() {
        let installed = native_installed.get(pkg_name);
        let repo = installed
            .map(|item| item.repo.clone())
            .filter(|repo| !repo.is_empty())
            .unwrap_or_else(|| record.origin_name.clone());
        let repo_label = if repo.is_empty() {
            "System Package".to_owned()
        } else {
            format!("System Package ({})", humanize_remote(&repo))
        };
        origins.push(OriginInfo {
            key: OriginKey::Native {
                package_name: pkg_name.clone(),
                repo,
            },
            display_label: repo_label,
            installed: installed.is_some_and(|item| item.installed),
            installed_version: installed
                .filter(|item| item.installed)
                .map(|item| item.version.clone()),
            available_version: installed.map(|item| item.version.clone()).or_else(|| {
                record
                    .releases
                    .first()
                    .map(|release| release.version.clone())
            }),
            download_size: None,
            installed_size: installed.and_then(|item| item.size_bytes),
            branch: None,
            eol_message: record.eol_date.clone(),
            verified: false,
            verified_website: None,
            permissions: Vec::new(),
        });
    }

    origins
}

fn merge_record_into(
    by_id: &mut HashMap<AppId, AppEntry>,
    record: AppStreamRecord,
    origins: Vec<OriginInfo>,
) {
    if let Some(existing) = by_id.get_mut(&record.id) {
        if existing.description_markup.is_empty() && !record.description_markup.is_empty() {
            existing.description_markup = record.description_markup;
        }
        if existing.screenshots.is_empty() && !record.screenshots.is_empty() {
            existing.screenshots = record.screenshots;
        }
        if matches!(
            existing.icon,
            IconSource::Fallback | IconSource::RemoteUrl(_)
        ) && matches!(
            record.icon,
            IconSource::LocalFile(_) | IconSource::Themed(_)
        ) {
            existing.icon = record.icon;
        }
        if existing.developer.is_none() {
            existing.developer = record.developer;
        }
        if existing.license.is_none() {
            existing.license = record.license;
        }
        if existing.age_rating.is_none() {
            existing.age_rating = record.age_rating;
        }
        if existing.releases.is_empty() {
            existing.releases = record.releases;
        }
        if existing.links.is_empty() {
            existing.links = record.links;
        }
        if existing.launchable_desktop_id.is_none() {
            existing.launchable_desktop_id = record.launchable_desktop_id;
        }
        for category in record.categories {
            if !existing.categories.contains(&category) {
                existing.categories.push(category);
            }
        }
        for origin in origins {
            existing.merge_origin(origin);
        }
        return;
    }

    by_id.insert(
        record.id.clone(),
        AppEntry {
            id: record.id,
            name: record.name,
            summary: record.summary,
            description_markup: record.description_markup,
            developer: record.developer,
            license: record.license,
            age_rating: record.age_rating,
            categories: record.categories,
            icon: record.icon,
            screenshots: record.screenshots,
            releases: record.releases,
            links: record.links,
            launchable_desktop_id: record.launchable_desktop_id,
            origins,
            featured: false,
        },
    );
}

fn append_orphan_installed_flatpaks(
    by_id: &mut HashMap<AppId, AppEntry>,
    installed: &[FlatpakInstalledState],
) {
    for item in installed {
        let origin = OriginInfo {
            key: OriginKey::Flatpak {
                scope: item.scope,
                remote: item.remote.clone(),
                ref_name: item.ref_name.clone(),
            },
            display_label: format!(
                "Flatpak ({} · {})",
                humanize_remote(&item.remote),
                match item.scope {
                    FlatpakScope::User => "User",
                    FlatpakScope::System => "System",
                }
            ),
            installed: true,
            installed_version: item.version.clone(),
            available_version: item.version.clone(),
            download_size: None,
            installed_size: Some(item.installed_size),
            branch: Some(item.branch.clone()),
            eol_message: item.eol.clone(),
            verified: false,
            verified_website: None,
            permissions: item.permissions.clone(),
        };

        if let Some(existing) = by_id.get_mut(&item.app_id) {
            existing.merge_origin(origin);
        } else {
            by_id.insert(
                item.app_id.clone(),
                AppEntry {
                    id: item.app_id.clone(),
                    name: item.name.clone(),
                    summary: item.summary.clone(),
                    description_markup: String::new(),
                    developer: None,
                    license: None,
                    age_rating: None,
                    categories: Vec::new(),
                    icon: IconSource::Themed(item.app_id.as_str().to_owned()),
                    screenshots: Vec::new(),
                    releases: Vec::new(),
                    links: AppLinks::default(),
                    launchable_desktop_id: Some(format!("{}.desktop", item.app_id)),
                    origins: vec![origin],
                    featured: false,
                },
            );
        }
    }
}

fn mark_featured(entries: &mut [AppEntry]) {
    let mut ranked: Vec<(usize, u32)> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| (index, quality_score(entry)))
        .filter(|(_, score)| *score >= 3)
        .collect();
    ranked.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| entries[a.0].name.cmp(&entries[b.0].name))
    });
    for (index, _) in ranked.into_iter().take(6) {
        entries[index].featured = true;
    }
}

fn quality_score(entry: &AppEntry) -> u32 {
    let mut score = 0_u32;
    if !entry.summary.is_empty() {
        score += 1;
    }
    if !entry.description_markup.is_empty() {
        score += 1;
    }
    if !matches!(entry.icon, IconSource::Fallback) {
        score += 2;
    }
    if !entry.screenshots.is_empty() {
        score += 2;
    }
    if entry.origins.iter().any(|origin| origin.verified) {
        score += 2;
    }
    if entry.has_source(SourceKind::Flatpak) && entry.has_source(SourceKind::Native) {
        score += 1;
    }
    score
}

pub fn humanize_remote(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "System".to_owned();
    }
    let mut chars = trimmed.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => "System".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record(id: &str, flatpak: bool) -> AppStreamRecord {
        AppStreamRecord {
            id: AppId::normalized(id),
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
        let merged = merge_catalog(records, &[], &native, true, true);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].origins.len(), 2);
        assert!(merged[0].is_installed());
        assert!(merged[0].has_source(SourceKind::Flatpak));
        assert!(merged[0].has_source(SourceKind::Native));
    }

    #[test]
    fn omits_native_origins_when_native_backend_is_unavailable() {
        let records = vec![sample_record("org.example.Demo", false)];
        let merged = merge_catalog(records, &[], &HashMap::new(), false, true);
        assert_eq!(merged.len(), 0);
    }

    #[test]
    fn omits_flatpak_origins_when_flatpak_backend_is_unavailable() {
        let records = vec![
            sample_record("org.example.Demo", true),
            sample_record("org.example.NativeOnly", false),
        ];
        let merged = merge_catalog(records, &[], &HashMap::new(), true, false);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].id.as_str(), "org.example.NativeOnly");
        assert!(merged[0].has_source(SourceKind::Native));
        assert!(!merged[0].has_source(SourceKind::Flatpak));
    }
}
