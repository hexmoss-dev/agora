pub mod appstream;
pub mod cache;
pub mod media;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use crate::{
    model::{
        AppEntry, AppId, AppLinks, Category, FlatpakScope, IconSource, OriginInfo, OriginKey,
        PermissionItem, ReleaseNote, Screenshot, SourceKind,
    },
    tr,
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
    pub inferred_pkgnames: Vec<String>,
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
    pub permissions: Option<Vec<PermissionItem>>,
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
    flatpak_remotes: &[(FlatpakScope, String)],
    native_installed: &HashMap<String, NativePackageState, S>,
    native_available: bool,
    flatpak_available: bool,
) -> Vec<Arc<AppEntry>> {
    let fp_by_ref: HashMap<(FlatpakScope, &str), &FlatpakInstalledState> = flatpak_installed
        .iter()
        .map(|item| ((item.scope, item.ref_name.as_str()), item))
        .collect();

    let mut usable: Vec<(AppStreamRecord, Vec<OriginInfo>)> = Vec::with_capacity(records.len());
    for record in records {
        let origins = build_origins_for_record(
            &record,
            &fp_by_ref,
            flatpak_remotes,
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
    entries.into_iter().map(Arc::new).collect()
}

pub fn reconcile_installed_state<S: std::hash::BuildHasher>(
    apps: &mut Vec<Arc<AppEntry>>,
    flatpak_installed: &[FlatpakInstalledState],
    native_installed: &HashMap<String, NativePackageState, S>,
    flatpak_available: bool,
) {
    let fp_by_ref: HashMap<(FlatpakScope, &str), (usize, &FlatpakInstalledState)> =
        flatpak_installed
            .iter()
            .enumerate()
            .map(|(index, item)| ((item.scope, item.ref_name.as_str()), (index, item)))
            .collect();
    let mut matched_fp: HashSet<usize> = HashSet::new();

    for entry_arc in apps.iter_mut() {
        let mut needs_update = false;
        for origin in &entry_arc.origins {
            match &origin.key {
                OriginKey::Flatpak {
                    scope, ref_name, ..
                } => {
                    let state = fp_by_ref
                        .get(&(*scope, ref_name.as_str()))
                        .map(|&(idx, item)| {
                            matched_fp.insert(idx);
                            item
                        });
                    if origin_differs_from_flatpak(origin, state) {
                        needs_update = true;
                    }
                }
                OriginKey::Native { package_name, .. } => {
                    if origin_differs_from_native(origin, native_installed.get(package_name)) {
                        needs_update = true;
                    }
                }
            }
        }
        if !needs_update {
            continue;
        }
        let entry = Arc::make_mut(entry_arc);
        for origin in &mut entry.origins {
            match &origin.key {
                OriginKey::Flatpak {
                    scope, ref_name, ..
                } => {
                    let state = fp_by_ref
                        .get(&(*scope, ref_name.as_str()))
                        .map(|&(_, item)| item);
                    apply_flatpak_state(origin, state);
                }
                OriginKey::Native { package_name, .. } => {
                    apply_native_state(origin, native_installed.get(package_name));
                }
            }
        }
    }

    if !flatpak_available {
        return;
    }
    let mut appended = false;
    for (index, item) in flatpak_installed.iter().enumerate() {
        if matched_fp.contains(&index) {
            continue;
        }
        let origin = installed_flatpak_origin(item);
        if let Some(existing) = apps
            .iter_mut()
            .find(|entry| entry.id.as_str().eq_ignore_ascii_case(item.app_id.as_str()))
        {
            Arc::make_mut(existing).merge_origin(origin);
        } else {
            apps.push(Arc::new(orphan_flatpak_entry(item, origin)));
            appended = true;
        }
    }
    if appended {
        apps.sort_by_key(|entry| entry.name.to_lowercase());
    }
}

fn origin_differs_from_flatpak(origin: &OriginInfo, state: Option<&FlatpakInstalledState>) -> bool {
    match state {
        Some(item) => {
            !origin.installed
                || origin.installed_version != item.version
                || origin.installed_size != Some(item.installed_size)
                || (item.eol.is_some() && origin.eol_message != item.eol)
        }
        None => origin.installed || origin.installed_version.is_some(),
    }
}

fn apply_flatpak_state(origin: &mut OriginInfo, state: Option<&FlatpakInstalledState>) {
    if let Some(item) = state {
        origin.installed = true;
        origin.installed_version.clone_from(&item.version);
        origin.installed_size = Some(item.installed_size);
        if item.eol.is_some() {
            origin.eol_message.clone_from(&item.eol);
        }
        if origin.permissions.is_none() && item.permissions.is_some() {
            origin.permissions.clone_from(&item.permissions);
        }
    } else {
        origin.installed = false;
        origin.installed_version = None;
        origin.installed_size = None;
    }
}

fn origin_differs_from_native(origin: &OriginInfo, state: Option<&NativePackageState>) -> bool {
    let installed = state.is_some_and(|item| item.installed);
    let version = state
        .filter(|item| item.installed)
        .map(|item| item.version.as_str());
    origin.installed != installed || origin.installed_version.as_deref() != version
}

fn apply_native_state(origin: &mut OriginInfo, state: Option<&NativePackageState>) {
    if let Some(item) = state
        && item.installed
    {
        origin.installed = true;
        origin.installed_version = Some(item.version.clone());
        if origin.available_version.is_none() {
            origin.available_version = Some(item.version.clone());
        }
    } else {
        origin.installed = false;
        origin.installed_version = None;
    }
}

fn installed_flatpak_origin(item: &FlatpakInstalledState) -> OriginInfo {
    OriginInfo {
        key: OriginKey::Flatpak {
            scope: item.scope,
            remote: item.remote.clone(),
            ref_name: item.ref_name.clone(),
        },
        display_label: tr!(
            "origin-flatpak-label",
            remote = humanize_remote(&item.remote),
            scope = match item.scope {
                FlatpakScope::User => tr!("scope-user"),
                FlatpakScope::System => tr!("scope-system"),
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
    }
}

fn orphan_flatpak_entry(item: &FlatpakInstalledState, origin: OriginInfo) -> AppEntry {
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
    }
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

fn resolve_flatpak_remote(
    scope: FlatpakScope,
    raw_remote: &str,
    installed_remote: Option<&str>,
    configured_remotes: &[(FlatpakScope, String)],
) -> String {
    if let Some(remote) = installed_remote.filter(|r| !r.is_empty()) {
        return remote.to_owned();
    }
    let scope_remotes: Vec<&str> = configured_remotes
        .iter()
        .filter(|(s, _)| *s == scope)
        .map(|(_, id)| id.as_str())
        .collect();
    if !raw_remote.is_empty()
        && !raw_remote.eq_ignore_ascii_case("flatpak")
        && (scope_remotes.is_empty() || scope_remotes.contains(&raw_remote))
    {
        return raw_remote.to_owned();
    }
    if scope_remotes.contains(&"flathub") {
        return "flathub".to_owned();
    }
    if let Some(&first) = scope_remotes.first() {
        return first.to_owned();
    }
    if !raw_remote.is_empty() && !raw_remote.eq_ignore_ascii_case("flatpak") {
        raw_remote.to_owned()
    } else {
        "flathub".to_owned()
    }
}

fn build_origins_for_record<S: std::hash::BuildHasher>(
    record: &AppStreamRecord,
    fp_by_ref: &HashMap<(FlatpakScope, &str), &FlatpakInstalledState>,
    flatpak_remotes: &[(FlatpakScope, String)],
    native_installed: &HashMap<String, NativePackageState, S>,
    native_available: bool,
    flatpak_available: bool,
) -> Vec<OriginInfo> {
    let mut origins = Vec::new();

    if flatpak_available && let Some(bundle) = &record.flatpak_bundle {
        let installed = fp_by_ref
            .get(&(record.scope, bundle.ref_name.as_str()))
            .copied();
        let resolved_remote = resolve_flatpak_remote(
            record.scope,
            &bundle.remote,
            installed.map(|item| item.remote.as_str()),
            flatpak_remotes,
        );
        let remote_title = humanize_remote(&resolved_remote);
        let scope_label = match record.scope {
            FlatpakScope::User => tr!("scope-user"),
            FlatpakScope::System => tr!("scope-system"),
        };
        origins.push(OriginInfo {
            key: OriginKey::Flatpak {
                scope: record.scope,
                remote: resolved_remote,
                ref_name: bundle.ref_name.clone(),
            },
            display_label: tr!(
                "origin-flatpak-label",
                remote = remote_title,
                scope = scope_label
            ),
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
            permissions: installed.and_then(|item| item.permissions.clone()),
        });
    } else if native_available {
        let pkg_name = record.native_pkgnames.first().or_else(|| {
            record
                .inferred_pkgnames
                .iter()
                .find(|candidate| native_installed.contains_key(candidate.as_str()))
        });
        if let Some(pkg_name) = pkg_name {
            let installed = native_installed.get(pkg_name);
            let repo = installed
                .map(|item| item.repo.clone())
                .filter(|repo| !repo.is_empty())
                .unwrap_or_else(|| record.origin_name.clone());
            let repo_label = if repo.is_empty() || repo == "os" {
                tr!("origin-native-plain")
            } else {
                tr!("origin-native-repo", repo = humanize_remote(&repo))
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
                permissions: Some(Vec::new()),
            });
        }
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
        let origin = installed_flatpak_origin(item);
        let lower = item.app_id.as_str().to_ascii_lowercase();
        let target_key = alias_index.get(&lower).cloned().unwrap_or(lower);
        if let Some(existing) = by_key.get_mut(&target_key) {
            existing.merge_origin(origin);
        } else {
            by_key.insert(target_key, orphan_flatpak_entry(item, origin));
        }
    }
}

fn mark_featured(entries: &mut [AppEntry]) {
    let mut ranked: Vec<(usize, u32, &str, u64)> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let latest_date = entry
                .releases
                .first()
                .and_then(|rel| rel.date.as_deref())
                .unwrap_or("");
            (
                index,
                quality_score(entry),
                latest_date,
                stable_mix(entry.id.as_str()),
            )
        })
        .filter(|(_, score, _, _)| *score >= 3)
        .collect();
    ranked.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| b.2.cmp(a.2))
            .then_with(|| a.3.cmp(&b.3))
    });
    let ranked_indices: Vec<usize> = ranked.into_iter().map(|(index, ..)| index).collect();

    let mut picked = 0_usize;
    let mut per_category: HashMap<Category, usize> = HashMap::new();
    let mut seen_names: HashSet<String> = HashSet::new();
    for &index in &ranked_indices {
        if picked >= 6 {
            break;
        }
        let primary = entries[index].categories.first().copied();
        if let Some(cat) = primary
            && per_category.get(&cat).copied().unwrap_or(0) >= 1
        {
            continue;
        }
        let lower_name = entries[index].name.to_lowercase();
        if !seen_names.insert(lower_name) {
            continue;
        }
        entries[index].featured = true;
        picked += 1;
        if let Some(cat) = primary {
            *per_category.entry(cat).or_default() += 1;
        }
    }
    if picked < 6 {
        for index in ranked_indices {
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

pub(crate) fn stable_mix(id: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in id.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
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
        return tr!("source-native");
    }
    if let Some(rest) = trimmed.strip_prefix("copr:") {
        let parts: Vec<&str> = rest.split(':').filter(|part| !part.is_empty()).collect();
        if parts.len() >= 3 {
            let owner = parts[parts.len() - 2];
            let project = parts[parts.len() - 1];
            return format!("COPR ({owner}/{project})");
        }
        if parts.len() == 2 {
            return format!("COPR ({}/{})", parts[0], parts[1]);
        }
    }
    let mut chars = trimmed.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => tr!("source-native"),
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

        let mut metainfo = sample_record("io.github.meridian_de.spiral", false);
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
            .find(|a| a.id.as_str() == "io.github.meridian_de.spiral")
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
}
