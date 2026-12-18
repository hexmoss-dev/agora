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
    pub aliases: Vec<AppId>,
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

    let mut usable: Vec<(AppStreamRecord, Vec<OriginInfo>)> = Vec::with_capacity(records.len());
    for record in records {
        let origins = build_origins_for_record(
            &record,
            &fp_by_ref,
            native_installed,
            native_available,
            flatpak_available,
        );
        if !origins.is_empty() {
            usable.push((record, origins));
        }
    }

    let groups = group_duplicate_records(&usable);
    let mut by_key: HashMap<String, AppEntry> = HashMap::with_capacity(groups.len());
    let mut alias_index: HashMap<String, String> = HashMap::new();
    let mut slots: Vec<Option<(AppStreamRecord, Vec<OriginInfo>)>> =
        usable.into_iter().map(Some).collect();

    for mut indices in groups {
        indices.sort_by_key(|&idx| {
            let rank = slots[idx]
                .as_ref()
                .map_or((0, 0, 0, 0), |(record, _)| record_canonical_rank(record));
            std::cmp::Reverse(rank)
        });
        let mut iter = indices.into_iter().filter_map(|idx| slots[idx].take());
        let Some((first_record, first_origins)) = iter.next() else {
            continue;
        };
        let canonical_key = first_record.id.as_str().to_ascii_lowercase();
        let mut entry = record_to_entry(first_record.clone(), first_origins);
        register_aliases(&first_record, &canonical_key, &mut alias_index);
        for (record, origins) in iter {
            register_aliases(&record, &canonical_key, &mut alias_index);
            merge_into_entry(&mut entry, record, origins);
        }
        by_key.insert(canonical_key, entry);
    }

    if flatpak_available {
        append_orphan_installed_flatpaks(&mut by_key, &alias_index, flatpak_installed);
    }

    let mut entries: Vec<AppEntry> = by_key.into_values().collect();
    mark_featured(&mut entries);
    entries.sort_by_key(|entry| entry.name.to_lowercase());
    entries
}

struct DisjointSet {
    parent: Vec<usize>,
}

impl DisjointSet {
    fn new(len: usize) -> Self {
        Self {
            parent: (0..len).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            let next = self.parent[x];
            self.parent[x] = self.parent[next];
            x = next;
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

fn group_duplicate_records(items: &[(AppStreamRecord, Vec<OriginInfo>)]) -> Vec<Vec<usize>> {
    let mut dsu = DisjointSet::new(items.len());
    let mut key_owner: HashMap<String, usize> = HashMap::with_capacity(items.len() * 2);

    let mut link = |dsu: &mut DisjointSet, key: String, idx: usize| {
        if let Some(&prev) = key_owner.get(&key) {
            dsu.union(prev, idx);
        } else {
            key_owner.insert(key, idx);
        }
    };

    for (idx, (record, _)) in items.iter().enumerate() {
        link(
            &mut dsu,
            format!("id:{}", record.id.as_str().to_ascii_lowercase()),
            idx,
        );
        for alias in &record.aliases {
            link(
                &mut dsu,
                format!("id:{}", alias.as_str().to_ascii_lowercase()),
                idx,
            );
        }
        if let Some(bundle) = &record.flatpak_bundle {
            link(
                &mut dsu,
                format!("fp:{}", bundle.ref_name.to_ascii_lowercase()),
                idx,
            );
        }
        if let Some(pkg) = record.native_pkgnames.first() {
            let name_key = record.name.trim().to_ascii_lowercase();
            link(&mut dsu, format!("pkg:{pkg}\0{name_key}"), idx);
        }
    }

    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for idx in 0..items.len() {
        let root = dsu.find(idx);
        groups.entry(root).or_default().push(idx);
    }
    groups.into_values().collect()
}

fn record_canonical_rank(record: &AppStreamRecord) -> (u8, u8, u8, usize) {
    let reverse_dns = u8::from(record.id.as_str().matches('.').count() >= 2);
    let has_aliases = u8::from(!record.aliases.is_empty());
    let richness = u8::from(record.verified)
        + u8::from(!record.screenshots.is_empty())
        + u8::from(!record.description_markup.is_empty())
        + u8::from(matches!(
            record.icon,
            IconSource::LocalFile(_) | IconSource::Themed(_)
        ));
    (reverse_dns, has_aliases, richness, record.id.as_str().len())
}

fn register_aliases(
    record: &AppStreamRecord,
    canonical_key: &str,
    alias_index: &mut HashMap<String, String>,
) {
    alias_index
        .entry(record.id.as_str().to_ascii_lowercase())
        .or_insert_with(|| canonical_key.to_owned());
    for alias in &record.aliases {
        alias_index
            .entry(alias.as_str().to_ascii_lowercase())
            .or_insert_with(|| canonical_key.to_owned());
    }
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

fn record_to_entry(record: AppStreamRecord, origins: Vec<OriginInfo>) -> AppEntry {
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
    }
}

fn merge_into_entry(existing: &mut AppEntry, record: AppStreamRecord, origins: Vec<OriginInfo>) {
    if existing.summary.is_empty() && !record.summary.is_empty() {
        existing.summary = record.summary;
    }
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
}

fn append_orphan_installed_flatpaks(
    by_key: &mut HashMap<String, AppEntry>,
    alias_index: &HashMap<String, String>,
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

        let lower = item.app_id.as_str().to_ascii_lowercase();
        let target_key = alias_index.get(&lower).cloned().unwrap_or(lower);
        if let Some(existing) = by_key.get_mut(&target_key) {
            existing.merge_origin(origin);
        } else {
            by_key.insert(
                target_key,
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

    let mut picked = 0_usize;
    let mut per_category: HashMap<Category, usize> = HashMap::new();
    for &(index, _) in &ranked {
        if picked >= 6 {
            break;
        }
        let primary = entries[index].categories.first().copied();
        if let Some(cat) = primary
            && per_category.get(&cat).copied().unwrap_or(0) >= 2
        {
            continue;
        }
        entries[index].featured = true;
        picked += 1;
        if let Some(cat) = primary {
            *per_category.entry(cat).or_default() += 1;
        }
    }
    if picked < 6 {
        for (index, _) in ranked {
            if picked >= 6 {
                break;
            }
            if !entries[index].featured {
                entries[index].featured = true;
                picked += 1;
            }
        }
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

        let merged = merge_catalog(vec![writer, calc], &[], &HashMap::new(), true, false);
        assert_eq!(merged.len(), 2);
    }
}
