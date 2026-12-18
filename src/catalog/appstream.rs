use std::path::PathBuf;

use libappstream::{
    BundleKind, Component, ComponentKind, ComponentScope, IconKind, ImageKind, LaunchableKind,
    Pool, PoolFlags, ProvidedKind, ScreenshotKind, UrlKind, prelude::*,
};

use crate::{
    catalog::{AppStreamRecord, FlatpakBundleRef},
    model::{AppId, AppLinks, Category, FlatpakScope, IconSource, ReleaseNote, Screenshot},
};

const MAX_RELEASES_PER_APP: usize = 8;
const MAX_SCREENSHOTS_PER_APP: usize = 12;
const PREFERRED_THUMB_WIDTH: u32 = 752;

pub fn load_pool_records(load_native: bool, load_flatpak: bool) -> Vec<AppStreamRecord> {
    if !load_native && !load_flatpak {
        return Vec::new();
    }
    let pool = Pool::new();
    if let Some(locale) = active_locale() {
        pool.set_locale(&locale);
    }
    let mut flags = PoolFlags::RESOLVE_ADDONS;
    if load_native {
        flags |= PoolFlags::LOAD_OS_CATALOG | PoolFlags::LOAD_OS_METAINFO;
    }
    if load_flatpak {
        flags |= PoolFlags::LOAD_FLATPAK;
    }
    pool.set_flags(flags);
    if let Err(error) = pool.load(libappstream::gio::Cancellable::NONE) {
        tracing::warn!("appstream pool load returned errors: {error}");
    }
    let Some(cbox) = pool.components() else {
        return Vec::new();
    };
    let components = cbox.as_array();
    let mut records = Vec::with_capacity(components.len());
    for component in components {
        if let Some(record) = convert_component(&component) {
            records.push(record);
        }
    }
    records
}

fn convert_component(component: &Component) -> Option<AppStreamRecord> {
    if !matches!(
        component.kind(),
        ComponentKind::DesktopApp | ComponentKind::WebApp | ComponentKind::ConsoleApp
    ) {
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

    let flatpak_bundle = extract_flatpak_bundle(component);
    let native_pkgnames: Vec<String> = component
        .pkgnames()
        .into_iter()
        .map(|pkg| pkg.to_string())
        .filter(|pkg| !pkg.is_empty())
        .collect();
    if flatpak_bundle.is_none() && native_pkgnames.is_empty() {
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

    let launchable_desktop_id = extract_launchable(component);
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
        icon: extract_icon(component),
        screenshots: extract_screenshots(component),
        releases: extract_releases(component),
        links: extract_links(component),
        launchable_desktop_id,
        flatpak_bundle,
        native_pkgnames,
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

fn extract_flatpak_bundle(component: &Component) -> Option<FlatpakBundleRef> {
    let bundle = component.bundle(BundleKind::Flatpak)?;
    let ref_name = bundle.id()?.to_string();
    if ref_name.is_empty() {
        return None;
    }
    let remote = component
        .origin()
        .map(|val| val.to_string())
        .filter(|val| !val.is_empty())
        .unwrap_or_else(|| "flathub".to_owned());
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

fn extract_icon(component: &Component) -> IconSource {
    let icons = component.icons();
    let best_local = icons
        .iter()
        .filter(|icon| matches!(icon.kind(), IconKind::Cached | IconKind::Local))
        .filter_map(|icon| {
            let path = PathBuf::from(icon.filename()?.as_str());
            path.is_file().then_some((icon.width(), path))
        })
        .max_by_key(|(width, _)| *width)
        .map(|(_, path)| IconSource::LocalFile(path));
    if let Some(local) = best_local {
        return local;
    }
    if let Some(stock) = component
        .icon_stock()
        .and_then(|icon| icon.name())
        .map(|name| name.to_string())
        .filter(|name| !name.is_empty())
    {
        return IconSource::Themed(stock);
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
        "All Ages".to_owned()
    } else {
        format!("{age}+")
    })
}

fn active_locale() -> Option<String> {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(raw) = std::env::var(var) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() && trimmed != "C" && trimmed != "POSIX" {
                let base = trimmed.split('.').next().unwrap_or(trimmed);
                return Some(base.to_owned());
            }
        }
    }
    None
}
