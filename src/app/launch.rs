use std::sync::Arc;

use crate::model::{AppEntry, Category, IconSource, MAX_SEARCH_APPS, SourceFilter};

use super::LaunchError;

const MORE_APPS_LIMIT: usize = 12;

pub(super) struct SearchDoc {
    name: String,
    summary: String,
    id: String,
    developer: Option<String>,
}

pub(super) fn build_search_index(apps: &[Arc<AppEntry>]) -> Vec<SearchDoc> {
    apps.iter()
        .map(|entry| SearchDoc {
            name: entry.name.to_lowercase(),
            summary: entry.summary.to_lowercase(),
            id: entry.id.as_str().to_lowercase(),
            developer: entry.developer.as_deref().map(str::to_lowercase),
        })
        .collect()
}

pub(super) fn compute_matching_apps(
    apps: &[Arc<AppEntry>],
    index: &[SearchDoc],
    query: &str,
    filter: SourceFilter,
) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(u8, usize)> = apps
        .iter()
        .zip(index.iter())
        .enumerate()
        .filter(|(_, (entry, _))| entry.matches_filter(filter))
        .filter_map(|(idx, (_, doc))| Some((doc_rank(doc, &needle)?, idx)))
        .collect();
    let cmp = |a: &(u8, usize), b: &(u8, usize)| {
        a.0.cmp(&b.0)
            .then_with(|| apps[a.1].name.cmp(&apps[b.1].name))
    };
    if scored.len() > MAX_SEARCH_APPS {
        scored.select_nth_unstable_by(MAX_SEARCH_APPS, cmp);
        scored.truncate(MAX_SEARCH_APPS);
    }
    scored.sort_by(cmp);
    scored.into_iter().map(|(_, idx)| idx).collect()
}

fn doc_rank(doc: &SearchDoc, needle: &str) -> Option<u8> {
    if doc.name == needle {
        return Some(0);
    }
    if doc.name.starts_with(needle) {
        return Some(1);
    }
    if doc.name.contains(needle) {
        return Some(2);
    }
    if doc.summary.contains(needle) {
        return Some(3);
    }
    if doc.id.contains(needle) {
        return Some(4);
    }
    doc.developer
        .as_deref()
        .is_some_and(|dev| dev.contains(needle))
        .then_some(5)
}

pub(super) fn compute_category_counts(apps: &[Arc<AppEntry>]) -> Arc<[(Category, usize)]> {
    let mut counts = [0_usize; Category::ALL.len()];
    for entry in apps {
        for category in &entry.categories {
            if let Some(pos) = Category::ALL.iter().position(|item| item == category) {
                counts[pos] += 1;
            }
        }
    }
    Category::ALL
        .into_iter()
        .zip(counts)
        .filter(|(_, count)| *count > 0)
        .collect::<Vec<_>>()
        .into()
}

pub(super) struct CategorySlices {
    pub(super) all: Arc<[Arc<AppEntry>]>,
    pub(super) flatpak: Arc<[Arc<AppEntry>]>,
    pub(super) native: Arc<[Arc<AppEntry>]>,
}

impl Default for CategorySlices {
    fn default() -> Self {
        Self {
            all: Arc::from([]),
            flatpak: Arc::from([]),
            native: Arc::from([]),
        }
    }
}

pub(super) fn compute_category_apps(
    apps: &[Arc<AppEntry>],
) -> [CategorySlices; Category::ALL.len()] {
    let mut all_buckets: [Vec<Arc<AppEntry>>; Category::ALL.len()] =
        std::array::from_fn(|_| Vec::new());
    let mut flatpak_buckets: [Vec<Arc<AppEntry>>; Category::ALL.len()] =
        std::array::from_fn(|_| Vec::new());
    let mut native_buckets: [Vec<Arc<AppEntry>>; Category::ALL.len()] =
        std::array::from_fn(|_| Vec::new());
    for entry in apps {
        let is_flatpak = entry.matches_filter(SourceFilter::Flatpak);
        let is_native = entry.matches_filter(SourceFilter::Native);
        for category in &entry.categories {
            if let Some(pos) = Category::ALL.iter().position(|item| item == category) {
                all_buckets[pos].push(Arc::clone(entry));
                if is_flatpak {
                    flatpak_buckets[pos].push(Arc::clone(entry));
                }
                if is_native {
                    native_buckets[pos].push(Arc::clone(entry));
                }
            }
        }
    }
    let mut all_iter = all_buckets.into_iter();
    let mut flatpak_iter = flatpak_buckets.into_iter();
    let mut native_iter = native_buckets.into_iter();
    std::array::from_fn(|_| CategorySlices {
        all: all_iter.next().unwrap_or_default().into(),
        flatpak: flatpak_iter.next().unwrap_or_default().into(),
        native: native_iter.next().unwrap_or_default().into(),
    })
}

pub(super) fn compute_featured_apps(apps: &[Arc<AppEntry>]) -> Arc<[Arc<AppEntry>]> {
    apps.iter()
        .filter(|entry| entry.featured)
        .take(6)
        .cloned()
        .collect::<Vec<_>>()
        .into()
}

pub(super) fn compute_installed_apps(apps: &[Arc<AppEntry>]) -> Arc<[Arc<AppEntry>]> {
    apps.iter()
        .filter(|entry| entry.is_installed())
        .cloned()
        .collect::<Vec<_>>()
        .into()
}

pub(super) fn compute_more_app_indices(apps: &[Arc<AppEntry>]) -> Vec<usize> {
    let mut candidates: Vec<(usize, u8, u8, u8, u8, &str, u64)> = apps
        .iter()
        .enumerate()
        .filter(|(_, entry)| !entry.featured)
        .map(|(index, entry)| {
            let latest_date = entry
                .releases
                .first()
                .and_then(|rel| rel.date.as_deref())
                .unwrap_or("");
            (
                index,
                u8::from(matches!(entry.icon, IconSource::Fallback)),
                u8::from(entry.summary.is_empty()),
                u8::from(entry.screenshots.is_empty()),
                u8::from(!entry.origins.iter().any(|o| o.verified)),
                latest_date,
                crate::catalog::stable_mix(entry.id.as_str()),
            )
        })
        .collect();
    candidates.sort_by(|a, b| {
        (a.1, a.2, a.3, a.4)
            .cmp(&(b.1, b.2, b.3, b.4))
            .then_with(|| b.5.cmp(a.5))
            .then_with(|| a.6.cmp(&b.6))
    });

    let mut picked = Vec::with_capacity(MORE_APPS_LIMIT);
    let mut per_category: std::collections::HashMap<Category, usize> =
        std::collections::HashMap::new();
    let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();
    for &(index, ..) in &candidates {
        if picked.len() >= MORE_APPS_LIMIT {
            break;
        }
        let primary = apps[index].categories.first().copied();
        if let Some(cat) = primary
            && per_category.get(&cat).copied().unwrap_or(0) >= 2
        {
            continue;
        }
        if !seen_names.insert(apps[index].name.to_lowercase()) {
            continue;
        }
        picked.push(index);
        if let Some(cat) = primary {
            *per_category.entry(cat).or_default() += 1;
        }
    }
    if picked.len() < MORE_APPS_LIMIT {
        for (index, ..) in candidates {
            if picked.len() >= MORE_APPS_LIMIT {
                break;
            }
            if !picked.contains(&index) {
                picked.push(index);
            }
        }
    }
    picked
}

pub(super) async fn launch_desktop_entry(
    desktop_id: String,
    token: Option<String>,
) -> Result<(), LaunchError> {
    let entry = meridian_loop::off_thread(move || meridian_desktop::apps::find(&desktop_id))
        .await
        .map_err(|_| LaunchError::WorkerPanicked)?
        .ok_or(LaunchError::NotFound)?;
    let bus = meridian_loop::bus::session().await.ok();
    let launch_cfg = meridian_desktop::launch::Launch {
        token,
        bus: bus.as_ref(),
        scope: true,
        ..meridian_desktop::launch::Launch::default()
    };
    meridian_desktop::launch::launch(&entry, &[], &launch_cfg)
        .await
        .map(drop)
        .map_err(|err| LaunchError::Failed(err.to_string()))
}
