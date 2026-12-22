use crate::model::{
    AppEntry, AppId, AppLinks, Category, FlatpakScope, IconSource, OriginInfo, OriginKey,
    ReleaseNote,
};

struct DemoSpec {
    id: &'static str,
    name: &'static str,
    summary: &'static str,
    developer: &'static str,
    license: &'static str,
    icon: &'static str,
    version: &'static str,
    pkg: &'static str,
    categories: &'static [Category],
    featured: bool,
    installed: bool,
}

const EXTRA_DEMO_APPS: &[DemoSpec] = &[
    DemoSpec {
        id: "org.inkscape.Inkscape",
        name: "Inkscape",
        summary: "Vector graphics editor for SVG illustrations and diagrams",
        developer: "Inkscape Project",
        license: "GPL-3.0-or-later",
        icon: "inkscape",
        version: "1.4.2",
        pkg: "inkscape",
        categories: &[Category::Graphics, Category::Create],
        featured: true,
        installed: false,
    },
    DemoSpec {
        id: "org.libreoffice.LibreOffice",
        name: "LibreOffice",
        summary: "Office suite for documents, spreadsheets, and presentations",
        developer: "The Document Foundation",
        license: "MPL-2.0",
        icon: "libreoffice-startcenter",
        version: "25.8.2",
        pkg: "libreoffice",
        categories: &[Category::Office],
        featured: true,
        installed: true,
    },
    DemoSpec {
        id: "org.godotengine.Godot",
        name: "Godot Engine",
        summary: "Cross-platform 2D and 3D game development engine",
        developer: "Godot Foundation",
        license: "MIT",
        icon: "godot",
        version: "4.5.1",
        pkg: "godot",
        categories: &[Category::Develop, Category::Games],
        featured: true,
        installed: false,
    },
    DemoSpec {
        id: "org.gimp.GIMP",
        name: "GIMP",
        summary: "Image editor for photo retouching, composition, and painting",
        developer: "GIMP Team",
        license: "GPL-3.0-or-later",
        icon: "gimp",
        version: "3.0.4",
        pkg: "gimp",
        categories: &[Category::Graphics, Category::Create],
        featured: false,
        installed: true,
    },
    DemoSpec {
        id: "com.obsproject.Studio",
        name: "OBS Studio",
        summary: "Live streaming and screen recording studio",
        developer: "OBS Project",
        license: "GPL-2.0-or-later",
        icon: "obs",
        version: "31.1.0",
        pkg: "obs-studio",
        categories: &[Category::AudioVideo, Category::Create],
        featured: false,
        installed: false,
    },
];

pub(super) fn append_extra_demo_apps(
    apps: &mut Vec<AppEntry>,
    native_available: bool,
    flatpak_available: bool,
) {
    for spec in EXTRA_DEMO_APPS {
        if let Some(entry) = build_demo_app(spec, native_available, flatpak_available) {
            apps.push(entry);
        }
    }
}

fn build_demo_origins(
    spec: &DemoSpec,
    native_available: bool,
    flatpak_available: bool,
) -> Vec<OriginInfo> {
    let mut origins = Vec::new();
    if flatpak_available {
        origins.push(OriginInfo {
            key: OriginKey::Flatpak {
                scope: FlatpakScope::User,
                remote: "flathub".to_owned(),
                ref_name: format!("app/{}/x86_64/stable", spec.id),
            },
            display_label: "Flatpak (Flathub · User)".to_owned(),
            installed: spec.installed,
            installed_version: spec.installed.then(|| spec.version.to_owned()),
            available_version: Some(spec.version.to_owned()),
            download_size: Some(68_000_000),
            installed_size: Some(210_000_000),
            branch: Some("stable".to_owned()),
            eol_message: None,
            verified: true,
            verified_website: None,
            permissions: Some(Vec::new()),
        });
    }
    if native_available {
        let native_installed = spec.installed && !flatpak_available;
        origins.push(OriginInfo {
            key: OriginKey::Native {
                package_name: spec.pkg.to_owned(),
                repo: "fedora".to_owned(),
            },
            display_label: "System Package (Fedora)".to_owned(),
            installed: native_installed,
            installed_version: native_installed.then(|| spec.version.to_owned()),
            available_version: Some(spec.version.to_owned()),
            download_size: Some(42_000_000),
            installed_size: Some(120_000_000),
            branch: None,
            eol_message: None,
            verified: false,
            verified_website: None,
            permissions: Some(Vec::new()),
        });
    }
    origins
}

fn build_demo_app(
    spec: &DemoSpec,
    native_available: bool,
    flatpak_available: bool,
) -> Option<AppEntry> {
    let origins = build_demo_origins(spec, native_available, flatpak_available);
    if origins.is_empty() {
        return None;
    }
    Some(AppEntry {
        id: AppId(spec.id.to_owned()),
        name: spec.name.to_owned(),
        summary: spec.summary.to_owned(),
        description_markup: format!("<p>{}.</p>", spec.summary),
        developer: Some(spec.developer.to_owned()),
        license: Some(spec.license.to_owned()),
        age_rating: Some("All Ages".to_owned()),
        categories: spec.categories.to_vec(),
        icon: IconSource::Themed(spec.icon.to_owned()),
        screenshots: Vec::new(),
        releases: vec![ReleaseNote {
            version: spec.version.to_owned(),
            date: Some("2026-12-01".to_owned()),
            description_markup: None,
        }],
        links: AppLinks::default(),
        launchable_desktop_id: Some(format!("{}.desktop", spec.id)),
        origins,
        featured: spec.featured,
    })
}
