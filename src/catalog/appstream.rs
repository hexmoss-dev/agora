use std::{collections::HashMap, path::PathBuf};

use libappstream::{
    BundleKind, Component, ComponentKind, ComponentScope, IconKind, ImageKind, LaunchableKind,
    Pool, PoolFlags, ProvidedKind, ScreenshotKind, UrlKind, prelude::*,
};
use meridian_desktop::Icon as DesktopIcon;

use crate::{
    catalog::{AppStreamRecord, FlatpakBundleRef},
    model::{AppId, AppLinks, Category, FlatpakScope, IconSource, ReleaseNote, Screenshot},
    tr,
};

const MAX_RELEASES_PER_APP: usize = 8;
const MAX_SCREENSHOTS_PER_APP: usize = 12;
const PREFERRED_THUMB_WIDTH: u32 = 752;

pub fn load_pool_records(load_native: bool, load_flatpak: bool) -> Vec<AppStreamRecord> {
    if !load_native && !load_flatpak {
        return Vec::new();
    }
    let desktop_icons = collect_desktop_icon_map();
    let mut flags = PoolFlags::empty();
    if load_native {
        flags |= PoolFlags::LOAD_OS_CATALOG | PoolFlags::LOAD_OS_METAINFO;
    }
    if load_flatpak {
        flags |= PoolFlags::LOAD_FLATPAK;
    }
    let records = load_pool_with_flags(flags, &desktop_icons);
    if load_flatpak
        && !records.iter().any(|rec| rec.flatpak_bundle.is_some())
        && has_flatpak_appstream_data()
    {
        drop(records);
        tracing::info!("reloading AppStream pool with IGNORE_CACHE_AGE for Flatpak catalog");
        return load_pool_with_flags(flags | PoolFlags::IGNORE_CACHE_AGE, &desktop_icons);
    }
    records
}

fn load_pool_with_flags(
    flags: PoolFlags,
    desktop_icons: &HashMap<String, IconSource>,
) -> Vec<AppStreamRecord> {
    let pool = Pool::new();
    if let Some(locale) = crate::i18n::active_locale() {
        pool.set_locale(&locale);
    }
    pool.set_flags(flags);
    if let Err(error) = pool.load(libappstream::gio::Cancellable::NONE) {
        tracing::warn!("appstream pool load returned errors: {error}");
    }
    let Some(cbox) = pool.components() else {
        return Vec::new();
    };
    let components = cbox.as_array();
    let app_count = components
        .iter()
        .filter(|component| is_app_component(component))
        .count();
    let mut records = Vec::with_capacity(app_count);
    for component in components {
        if let Some(record) = convert_component(&component, desktop_icons) {
            records.push(record);
        }
    }
    records
}

fn is_app_component(component: &Component) -> bool {
    matches!(
        component.kind(),
        ComponentKind::DesktopApp | ComponentKind::WebApp | ComponentKind::ConsoleApp
    )
}

fn has_flatpak_appstream_data() -> bool {
    let candidates = [
        PathBuf::from("/var/lib/flatpak/appstream"),
        meridian_dirs::data_home().join("flatpak").join("appstream"),
    ];
    candidates.into_iter().any(|dir| {
        std::fs::read_dir(dir)
            .ok()
            .and_then(|mut entries| entries.next())
            .is_some()
    })
}

fn collect_desktop_icon_map() -> HashMap<String, IconSource> {
    let mut map = HashMap::new();
    for entry in meridian_desktop::apps::all() {
        let Some(icon) = entry.icon() else {
            continue;
        };
        let source = match icon {
            DesktopIcon::File(path) if path.is_file() => IconSource::LocalFile(path),
            DesktopIcon::Named(name) if !name.is_empty() => IconSource::Themed(name),
            DesktopIcon::File(_) | DesktopIcon::Named(_) => continue,
        };
        let normalized = AppId::normalized(entry.id()).as_str().to_ascii_lowercase();
        map.entry(normalized).or_insert(source);
    }
    map
}

fn convert_component(
    component: &Component,
    desktop_icons: &HashMap<String, IconSource>,
) -> Option<AppStreamRecord> {
    if !is_app_component(component) {
        return None;
    }
    let raw_id = component.id()?.to_string();
    let name = component.name()?.to_string();
    if name.trim().is_empty() {
        return None;
    }
    let id = AppId::normalized(&raw_id);
    let summary = component
        .summary()
        .map(|text| text.to_string())
        .unwrap_or_default();
    let description_markup = component
        .description()
        .map(|text| text.to_string())
        .unwrap_or_default();

    let launchable_desktop_id = extract_launchable(component);
    let icon = extract_icon(
        component,
        &id,
        launchable_desktop_id.as_deref(),
        desktop_icons,
    );
    let flatpak_bundle = extract_flatpak_bundle(component, &icon);
    let native_pkgnames: Vec<String> = component
        .pkgnames()
        .into_iter()
        .map(|pkg| pkg.to_string())
        .filter(|pkg| !pkg.is_empty())
        .collect();
    let inferred_pkgnames = if flatpak_bundle.is_none()
        && native_pkgnames.is_empty()
        && launchable_desktop_id.is_some()
    {
        infer_native_pkgnames(component, &id)
    } else {
        Vec::new()
    };
    if flatpak_bundle.is_none() && native_pkgnames.is_empty() && inferred_pkgnames.is_empty() {
        return None;
    }

    let verified = component
        .custom_value("flathub::verification::verified")
        .is_some_and(|val| val.as_str() == "true");
    let verified_website = component
        .custom_value("flathub::verification::website")
        .or_else(|| component.custom_value("flathub::verification::login_name"))
        .map(|val| val.to_string());
    let developer = component
        .project_group()
        .map(|val| val.to_string())
        .or_else(|| verified_website.clone());

    let scope = match component.scope() {
        ComponentScope::User => FlatpakScope::User,
        _ => FlatpakScope::System,
    };

    let aliases = extract_aliases(component, launchable_desktop_id.as_deref());

    Some(AppStreamRecord {
        id,
        aliases,
        name,
        summary,
        description_markup,
        developer,
        license: component.project_license().map(|val| val.to_string()),
        age_rating: extract_age_rating(component),
        categories: extract_categories(component),
        icon,
        screenshots: extract_screenshots(component),
        releases: extract_releases(component),
        links: extract_links(component),
        launchable_desktop_id,
        flatpak_bundle,
        native_pkgnames,
        inferred_pkgnames,
        origin_name: component
            .origin()
            .map(|val| val.to_string())
            .unwrap_or_default(),
        scope,
        verified,
        verified_website,
        eol_date: component.date_eol().map(|val| val.to_string()),
    })
}

fn extract_flatpak_bundle(component: &Component, icon: &IconSource) -> Option<FlatpakBundleRef> {
    let bundle = component.bundle(BundleKind::Flatpak)?;
    let ref_name = bundle.id()?.to_string();
    if ref_name.is_empty() {
        return None;
    }
    let remote_from_icon = match icon {
        IconSource::LocalFile(path) => remote_name_from_icon_path(path),
        _ => None,
    };
    let origin = component
        .origin()
        .map(|val| val.to_string())
        .filter(|val| !val.is_empty() && !val.eq_ignore_ascii_case("flatpak"));
    let remote = remote_from_icon.or(origin).unwrap_or_default();
    let branch = component
        .branch()
        .map(|val| val.to_string())
        .or_else(|| ref_name.split('/').nth(3).map(str::to_owned));
    Some(FlatpakBundleRef {
        ref_name,
        remote,
        branch,
    })
}

fn remote_name_from_icon_path(path: &std::path::Path) -> Option<String> {
    let mut prev2: Option<&str> = None;
    let mut prev1: Option<&str> = None;
    for part in path.iter().filter_map(std::ffi::OsStr::to_str) {
        if prev2 == Some("flatpak") && prev1 == Some("appstream") && !part.is_empty() {
            return Some(part.to_owned());
        }
        prev2 = prev1;
        prev1 = Some(part);
    }
    None
}

fn infer_native_pkgnames(component: &Component, id: &AppId) -> Vec<String> {
    let mut candidates = Vec::new();
    let mut push = |raw: &str| {
        let candidate = raw.trim().to_ascii_lowercase();
        if !candidate.is_empty()
            && candidate
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '+'))
            && !candidates.contains(&candidate)
        {
            candidates.push(candidate);
        }
    };
    if let Some(provided) = component.provided_for_kind(ProvidedKind::Binary) {
        for item in provided.items() {
            push(item.as_str());
        }
    }
    if let Some(last) = id.as_str().rsplit('.').next() {
        push(last);
    }
    candidates
}

fn extract_categories(component: &Component) -> Vec<Category> {
    let mut categories = Vec::new();
    for raw in component.categories() {
        if let Some(cat) = Category::from_appstream_name(raw.as_str())
            && !categories.contains(&cat)
        {
            categories.push(cat);
        }
    }
    categories
}

fn extract_icon(
    component: &Component,
    id: &AppId,
    launchable_desktop_id: Option<&str>,
    desktop_icons: &HashMap<String, IconSource>,
) -> IconSource {
    let icons = component.icons();
    if let Some(best_icon) = icons
        .iter()
        .filter(|icon| {
            matches!(icon.kind(), IconKind::Cached | IconKind::Local) && icon.filename().is_some()
        })
        .max_by_key(|icon| icon.width())
    {
        if let Some(name) = best_icon.filename() {
            let best_path = PathBuf::from(name.as_str());
            if best_path.is_file() {
                return IconSource::LocalFile(best_path);
            }
        }
        let mut local_candidates: Vec<(u32, PathBuf)> = icons
            .iter()
            .filter(|icon| matches!(icon.kind(), IconKind::Cached | IconKind::Local))
            .filter_map(|icon| Some((icon.width(), PathBuf::from(icon.filename()?.as_str()))))
            .collect();
        local_candidates.sort_by_key(|item| std::cmp::Reverse(item.0));
        if let Some(path) = local_candidates
            .into_iter()
            .map(|(_, path)| path)
            .find(|path| path.is_file())
        {
            return IconSource::LocalFile(path);
        }
    }
    if let Some(stock) = component
        .icon_stock()
        .and_then(|icon| icon.name())
        .map(|name| name.to_string())
        .filter(|name| !name.is_empty())
    {
        return IconSource::Themed(stock);
    }
    if let Some(desktop_id) = launchable_desktop_id {
        let key = AppId::normalized(desktop_id).as_str().to_ascii_lowercase();
        if let Some(found) = desktop_icons.get(&key) {
            return found.clone();
        }
    }
    if let Some(found) = desktop_icons.get(&id.as_str().to_ascii_lowercase()) {
        return found.clone();
    }
    let remote = icons
        .iter()
        .filter(|icon| icon.kind() == IconKind::Remote)
        .filter_map(|icon| Some((icon.width(), icon.url()?.to_string())))
        .max_by_key(|(width, _)| *width)
        .map(|(_, url)| IconSource::RemoteUrl(url));
    remote.unwrap_or(IconSource::Fallback)
}

fn extract_aliases(component: &Component, launchable: Option<&str>) -> Vec<AppId> {
    let mut aliases: Vec<AppId> = Vec::new();
    let mut push = |raw: &str| {
        let normalized = AppId::normalized(raw);
        if !normalized.as_str().is_empty()
            && !aliases
                .iter()
                .any(|item| item.as_str().eq_ignore_ascii_case(normalized.as_str()))
        {
            aliases.push(normalized);
        }
    };
    for replaced in component.replaces() {
        push(replaced.as_str());
    }
    if let Some(provided) = component.provided_for_kind(ProvidedKind::Id) {
        for item in provided.items() {
            push(item.as_str());
        }
    }
    if let Some(desktop_id) = launchable {
        push(desktop_id);
    }
    aliases
}

fn extract_screenshots(component: &Component) -> Vec<Screenshot> {
    let mut shots: Vec<Screenshot> = Vec::new();
    for shot in component
        .screenshots_all()
        .into_iter()
        .take(MAX_SCREENSHOTS_PER_APP)
    {
        let mut images = shot.images();
        if images.is_empty() {
            images = shot.images_all();
        }
        let full_url = images
            .iter()
            .filter(|img| img.kind() == ImageKind::Source)
            .find_map(|img| img.url().map(|val| val.to_string()))
            .or_else(|| {
                images
                    .iter()
                    .find_map(|img| img.url().map(|val| val.to_string()))
            });
        let Some(full_url) = full_url else {
            continue;
        };
        if shots.iter().any(|existing| existing.full_url == full_url) {
            continue;
        }
        let thumbnail_url = images
            .iter()
            .filter(|img| {
                img.kind() == ImageKind::Thumbnail && img.width() <= PREFERRED_THUMB_WIDTH
            })
            .max_by_key(|img| img.width())
            .and_then(|img| img.url().map(|val| val.to_string()));
        shots.push(Screenshot {
            caption: shot.caption().map(|val| val.to_string()),
            thumbnail_url,
            full_url,
            cached_thumbnail: None,
            cached_full: None,
            is_default: shot.kind() == ScreenshotKind::Default,
            load_failed: false,
        });
    }
    shots.sort_by_key(|shot| !shot.is_default);
    shots
}

fn extract_releases(component: &Component) -> Vec<ReleaseNote> {
    let Some(list) = component.releases_plain() else {
        return Vec::new();
    };
    list.entries()
        .into_iter()
        .take(MAX_RELEASES_PER_APP)
        .filter_map(|release| {
            let version = release.version()?.to_string();
            Some(ReleaseNote {
                version,
                date: release.date().map(|val| val.to_string()),
                description_markup: release.description().map(|val| val.to_string()),
            })
        })
        .collect()
}

fn extract_links(component: &Component) -> AppLinks {
    AppLinks {
        homepage: component.url(UrlKind::Homepage).map(|val| val.to_string()),
        bugtracker: component
            .url(UrlKind::Bugtracker)
            .map(|val| val.to_string()),
        donation: component.url(UrlKind::Donation).map(|val| val.to_string()),
        vcs_browser: component
            .url(UrlKind::VcsBrowser)
            .map(|val| val.to_string()),
    }
}

fn extract_launchable(component: &Component) -> Option<String> {
    component
        .launchable(LaunchableKind::DesktopId)
        .and_then(|launchable| launchable.entries().into_iter().next())
        .map(|entry| entry.to_string())
}

fn extract_age_rating(component: &Component) -> Option<String> {
    let rating = component
        .content_rating("oars-1.1")
        .or_else(|| component.content_rating("oars-1.0"))?;
    let age = rating.minimum_age();
    Some(if age == 0 {
        tr!("age-rating-all")
    } else {
        format!("{age}+")
    })
}

#[cfg(test)]
mod tests;
