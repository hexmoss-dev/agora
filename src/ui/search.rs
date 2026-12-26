use std::{rc::Rc, sync::Arc};

use meridian_style::DIM;
use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    model::{ActiveJob, AppEntry, FlatpakScope, SourceFilter, SourceKind, SystemPackage},
    tr,
    ui::widgets::{
        app_icon_view, boxed_lazy_list, job_progress_row, source_filter_bar, source_kind_label,
    },
};

const LAZY_LIST_THRESHOLD: usize = 24;

pub fn view(app: &Agora) -> View<Message> {
    let matched_apps: Vec<&Arc<AppEntry>> = app
        .matching_app_indices()
        .iter()
        .filter_map(|&index| app.apps.get(index))
        .collect();
    let system_packages = app.filtered_system_packages();
    let preferred = SourceKind::from(app.prefs.preferred_source);
    let preferred_scope = FlatpakScope::from(app.prefs.flatpak_scope);
    let show_source_badge = app.has_multiple_sources();

    let mut page_sections: Vec<View<Message>> = vec![source_filter_bar(
        app.search_filter,
        app.flatpak_availability.is_available(),
        app.native_availability.is_available(),
        true,
        Message::SetSearchFilter,
    )];

    let system_loading = app.system_search_loading
        && app.prefs.show_system_packages
        && app.native_availability.is_available()
        && app.search_filter != SourceFilter::Flatpak;

    if matched_apps.is_empty() && system_packages.is_empty() && !system_loading {
        let empty_view = empty_state("system-search-symbolic", tr!("empty-search-title"))
            .description(tr!("empty-search-body"))
            .action(tr!("action-clear-search"), Message::ClearSearch);
        page_sections.push(empty_view.into());
        return sections(page_sections)
            .margin(Insets {
                top: 8.0,
                ..Insets::default()
            })
            .into();
    }

    if !matched_apps.is_empty() {
        page_sections.push(apps_section(
            &matched_apps,
            preferred,
            preferred_scope,
            show_source_badge,
        ));
    }

    if system_loading {
        let row_view =
            list_row(tr!("search-system-loading")).prefix(spinner().min_size(16.0, 16.0));
        page_sections.push(
            section(tr!("search-system-packages"))
                .rows([row_view])
                .into(),
        );
    } else if !system_packages.is_empty() {
        page_sections.push(system_packages_section(app, &system_packages));
    }

    sections(page_sections)
        .margin(Insets {
            top: 8.0,
            ..Insets::default()
        })
        .into()
}

fn apps_section(
    matched_apps: &[&Arc<AppEntry>],
    preferred: SourceKind,
    preferred_scope: FlatpakScope,
    show_source_badge: bool,
) -> View<Message> {
    if matched_apps.len() > LAZY_LIST_THRESHOLD {
        let owned: Rc<Vec<Arc<AppEntry>>> =
            Rc::new(matched_apps.iter().map(|entry| Arc::clone(entry)).collect());
        let count = owned.len();
        let list = boxed_lazy_list(count, 62.0, move |index| {
            search_app_row(&owned[index], preferred, preferred_scope, show_source_badge)
        });
        return section(tr!("search-applications")).content(list).into();
    }
    let rows: Vec<View<Message>> = matched_apps
        .iter()
        .map(|entry| search_app_row(entry, preferred, preferred_scope, show_source_badge))
        .collect();
    section(tr!("search-applications")).rows(rows).into()
}

fn search_app_row(
    entry: &AppEntry,
    preferred: SourceKind,
    preferred_scope: FlatpakScope,
    show_source_badge: bool,
) -> View<Message> {
    let source_text = entry
        .default_origin(preferred, preferred_scope)
        .map(|origin| source_kind_label(origin.key.source_kind()))
        .unwrap_or_default();
    let mut row_view = list_row(entry.name.clone())
        .subtitle(entry.summary.clone())
        .prefix(app_icon_view(&entry.icon, 40.0))
        .on_press(Message::OpenApp(entry.id.clone()));
    if entry.is_installed() {
        row_view = row_view.suffix(badge(tr!("badge-installed"), BadgeKind::Success));
    } else if show_source_badge && !source_text.is_empty() {
        row_view = row_view.suffix(badge(source_text, BadgeKind::Neutral));
    }
    row_view.into()
}

fn system_packages_section(app: &Agora, system_packages: &[&SystemPackage]) -> View<Message> {
    let online = app.network_online;
    if system_packages.len() > LAZY_LIST_THRESHOLD {
        let owned: Rc<Vec<(SystemPackage, Option<ActiveJob>)>> = Rc::new(
            system_packages
                .iter()
                .map(|pkg| {
                    let job = app.job_for_target(&pkg.origin_key().stable_id()).cloned();
                    ((*pkg).clone(), job)
                })
                .collect(),
        );
        let count = owned.len();
        let list = boxed_lazy_list(count, 58.0, move |index| {
            let (pkg, job) = &owned[index];
            system_package_row(pkg, job.as_ref(), online)
        });
        return section(tr!("search-system-packages"))
            .description(tr!("search-system-packages-desc"))
            .content(list)
            .into();
    }
    let rows: Vec<View<Message>> = system_packages
        .iter()
        .map(|pkg| {
            let job = app.job_for_target(&pkg.origin_key().stable_id());
            system_package_row(pkg, job, online)
        })
        .collect();
    section(tr!("search-system-packages"))
        .description(tr!("search-system-packages-desc"))
        .rows(rows)
        .into()
}

fn system_package_row(
    pkg: &SystemPackage,
    active_job: Option<&ActiveJob>,
    network_online: bool,
) -> View<Message> {
    if let Some(job) = active_job {
        return job_progress_row(job);
    }
    let origin = pkg.origin_key();
    let summary = pkg.summary.trim();
    let subtitle = if summary.is_empty() {
        pkg.version.clone()
    } else if pkg.version.is_empty() {
        summary.to_owned()
    } else {
        format!("{summary} · {}", pkg.version)
    };
    let action_btn: View<Message> = if pkg.installed {
        button(tr!("action-uninstall"))
            .small()
            .on_press(Message::RequestRemove {
                app_id: None,
                app_name: pkg.name.clone(),
                origin,
            })
            .into()
    } else {
        button(tr!("action-install"))
            .small()
            .enabled(network_online)
            .on_press(Message::InstallOrigin {
                app_id: None,
                app_name: pkg.name.clone(),
                origin,
            })
            .into()
    };
    list_row(pkg.name.clone())
        .subtitle(subtitle)
        .prefix(icon("package-x-generic-symbolic", 20.0).color(Paint::Foreground(DIM)))
        .suffix(action_btn)
        .into()
}
