use meridian_style::DIM;
use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    format::format_bytes,
    model::{AppEntry, SourceFilter},
    tr,
    ui::widgets::{app_icon_view, job_progress_row, source_filter_bar, source_kind_label},
};

pub fn view(app: &Agora) -> View<Message> {
    let mut page_sections: Vec<View<Message>> = Vec::new();

    let jobs = app.active_jobs_sorted();
    if !jobs.is_empty() {
        let rows: Vec<View<Message>> = jobs.into_iter().map(job_progress_row).collect();
        page_sections.push(section(tr!("installed-active-jobs")).rows(rows).into());
    }

    if app.has_multiple_sources() {
        page_sections.push(source_filter_bar(
            app.installed_filter,
            true,
            true,
            false,
            Message::SetInstalledFilter,
        ));
    }

    let installed_apps: Vec<&AppEntry> = app
        .apps
        .iter()
        .filter(|entry| {
            entry.is_installed() && matches_installed_filter(entry, app.installed_filter)
        })
        .collect();

    if installed_apps.is_empty() {
        page_sections.push(
            empty_state("package-x-generic-symbolic", tr!("empty-installed-title"))
                .description(tr!("empty-installed-body"))
                .into(),
        );
    } else {
        let rows: Vec<View<Message>> = installed_apps
            .into_iter()
            .map(|entry| installed_app_row(app, entry))
            .collect();
        page_sections.push(section(tr!("installed-applications")).rows(rows).into());
    }

    if !app.runtimes.is_empty() {
        page_sections.push(runtimes_section(app));
    }

    sections(page_sections)
        .margin(Insets {
            top: 12.0,
            ..Insets::default()
        })
        .into()
}

fn matches_installed_filter(entry: &AppEntry, filter: SourceFilter) -> bool {
    match filter {
        SourceFilter::Flatpak => entry.origins.iter().any(|origin| {
            origin.installed && origin.key.source_kind() == crate::model::SourceKind::Flatpak
        }),
        SourceFilter::Native => entry.origins.iter().any(|origin| {
            origin.installed && origin.key.source_kind() == crate::model::SourceKind::Native
        }),
        SourceFilter::All | SourceFilter::Installed => true,
    }
}

fn installed_app_row(app: &Agora, entry: &AppEntry) -> View<Message> {
    let installed_origin = entry.origins.iter().find(|origin| origin.installed);
    if let Some(origin) = installed_origin
        && let Some(job) = app.job_for_target(&origin.key.stable_id())
    {
        return job_progress_row(job);
    }

    let subtitle = installed_origin.map_or_else(
        || entry.summary.clone(),
        |origin| {
            let source = source_kind_label(origin.key.source_kind());
            match origin.installed_version.as_deref() {
                Some(version) => format!("{version} · {source}"),
                None => source,
            }
        },
    );

    let mut row_view = list_row(entry.name.clone())
        .subtitle(subtitle)
        .prefix(app_icon_view(&entry.icon, 40.0))
        .on_press(Message::OpenApp(entry.id.clone()));

    if let Some(origin) = installed_origin {
        let remove_btn = button(tr!("action-uninstall"))
            .small()
            .on_press(Message::RequestRemove {
                app_id: Some(entry.id.clone()),
                app_name: entry.name.clone(),
                origin: origin.key.clone(),
            });
        row_view = row_view.suffix(remove_btn);
    }

    row_view.into()
}

fn runtimes_section(app: &Agora) -> View<Message> {
    let mut rows: Vec<View<Message>> = Vec::new();
    let unused_count = app.runtimes.iter().filter(|rt| rt.unused).count();
    let unused_bytes: u64 = app
        .runtimes
        .iter()
        .filter(|rt| rt.unused)
        .map(|rt| rt.installed_size)
        .sum();

    if unused_count > 0 {
        let cleanup_row = list_row(tr!("runtimes-unused-title", count = unused_count as u64))
            .subtitle(tr!(
                "runtimes-unused-size",
                size = format_bytes(unused_bytes)
            ))
            .prefix(icon("user-trash-symbolic", 18.0).color(Paint::Foreground(DIM)))
            .suffix(
                button(tr!("action-remove-unused"))
                    .small()
                    .on_press(Message::RemoveUnusedRuntimes),
            );
        rows.push(cleanup_row.into());
    }

    for runtime in &app.runtimes {
        let kind_label = if runtime.is_addon {
            tr!("runtime-kind-addon")
        } else {
            tr!("runtime-kind-runtime")
        };
        let subtitle = format!(
            "{} · {} · {}",
            runtime.branch,
            kind_label,
            format_bytes(runtime.installed_size)
        );
        let mut row_view = list_row(runtime.name.clone())
            .subtitle(subtitle)
            .prefix(icon("application-x-addon-symbolic", 18.0).color(Paint::Foreground(DIM)));
        if runtime.unused {
            row_view = row_view.suffix(badge(tr!("badge-unused"), BadgeKind::Warning));
        }
        rows.push(row_view.into());
    }

    let summary_sub = tr!("runtimes-summary", count = app.runtimes.len() as u64);
    let expander = expander_row(tr!("installed-runtimes"), rows)
        .subtitle(summary_sub)
        .prefix(icon("application-x-addon-symbolic", 20.0));

    card_list([expander]).into()
}
