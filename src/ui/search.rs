use meridian_style::DIM;
use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    model::{SourceKind, SystemPackage},
    tr,
    ui::widgets::{app_icon_view, job_progress_row, source_filter_bar, source_kind_label},
};

pub fn view(app: &Agora) -> View<Message> {
    let matched_apps = app.matching_apps();
    let system_packages = app.filtered_system_packages();
    let preferred = SourceKind::from(app.prefs.preferred_source);
    let show_source_badge = app.has_multiple_sources();

    let mut page_sections: Vec<View<Message>> = vec![source_filter_bar(
        app.search_filter,
        app.flatpak_availability.is_available(),
        app.native_availability.is_available(),
        true,
        Message::SetSearchFilter,
    )];

    if matched_apps.is_empty() && system_packages.is_empty() && !app.system_search_loading {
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
        let rows: Vec<View<Message>> = matched_apps
            .iter()
            .map(|entry| {
                let source_text = entry
                    .default_origin(preferred)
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
            })
            .collect();
        page_sections.push(section(tr!("search-applications")).rows(rows).into());
    }

    if app.system_search_loading {
        let row_view =
            list_row(tr!("search-system-loading")).prefix(spinner().min_size(16.0, 16.0));
        page_sections.push(
            section(tr!("search-system-packages"))
                .rows([row_view])
                .into(),
        );
    } else if !system_packages.is_empty() {
        let rows: Vec<View<Message>> = system_packages
            .iter()
            .map(|pkg| system_package_row(app, pkg))
            .collect();
        page_sections.push(
            section(tr!("search-system-packages"))
                .description(tr!("search-system-packages-desc"))
                .rows(rows)
                .into(),
        );
    }

    sections(page_sections)
        .margin(Insets {
            top: 8.0,
            ..Insets::default()
        })
        .into()
}

fn system_package_row(app: &Agora, pkg: &SystemPackage) -> View<Message> {
    let origin = pkg.origin_key();
    if let Some(job) = app.job_for_target(&origin.stable_id()) {
        return job_progress_row(job);
    }
    let subtitle = format!("{} · {}", pkg.summary, pkg.version);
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
