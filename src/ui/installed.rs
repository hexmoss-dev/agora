use std::{collections::HashMap, rc::Rc, sync::Arc};

use meridian_style::DIM;
use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    format::format_bytes,
    model::{ActiveJob, AppEntry, OriginInfo, RuntimeEntry, SourceFilter, SourceKind},
    tr,
    ui::widgets::{
        app_icon_view, boxed_lazy_list, job_progress_row, source_filter_bar, source_kind_label,
    },
};

const LAZY_LIST_THRESHOLD: usize = 24;

struct InstalledAppsKey {
    catalog_rev: u64,
    jobs_rev: u64,
    filter: SourceFilter,
    apps: Arc<[Arc<AppEntry>]>,
    jobs_by_target: HashMap<String, ActiveJob>,
}

impl PartialEq for InstalledAppsKey {
    fn eq(&self, other: &Self) -> bool {
        self.catalog_rev == other.catalog_rev
            && self.jobs_rev == other.jobs_rev
            && self.filter == other.filter
    }
}

struct RuntimesKey {
    runtimes_rev: u64,
    removing_unused: bool,
    runtimes: Vec<RuntimeEntry>,
}

impl PartialEq for RuntimesKey {
    fn eq(&self, other: &Self) -> bool {
        self.runtimes_rev == other.runtimes_rev && self.removing_unused == other.removing_unused
    }
}

pub fn view(app: &Agora) -> View<Message> {
    let mut page_sections: Vec<View<Message>> = Vec::with_capacity(4);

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

    let jobs_by_target = if app.jobs.is_empty() {
        HashMap::new()
    } else {
        app.jobs
            .values()
            .map(|job| (job.target_key.clone(), job.clone()))
            .collect()
    };
    page_sections.push(memo(
        InstalledAppsKey {
            catalog_rev: app.catalog_rev(),
            jobs_rev: app.jobs_rev(),
            filter: app.installed_filter,
            apps: app.installed_apps(),
            jobs_by_target,
        },
        build_installed_apps_section,
    ));

    if !app.runtimes.is_empty() {
        page_sections.push(memo(
            RuntimesKey {
                runtimes_rev: app.runtimes_rev(),
                removing_unused: app.is_removing_unused(),
                runtimes: app.runtimes.clone(),
            },
            build_runtimes_section,
        ));
    }

    sections(page_sections)
        .margin(Insets {
            top: 12.0,
            ..Insets::default()
        })
        .into()
}

fn build_installed_apps_section(data: &InstalledAppsKey) -> View<Message> {
    let installed_items: Vec<(&Arc<AppEntry>, &OriginInfo, bool)> = data
        .apps
        .iter()
        .flat_map(|entry| {
            let multi = entry.origins.iter().filter(|o| o.installed).count() > 1;
            entry
                .origins
                .iter()
                .filter(move |origin| {
                    origin.installed && matches_origin_filter(origin, data.filter)
                })
                .map(move |origin| (entry, origin, multi))
        })
        .collect();

    if installed_items.is_empty() {
        return empty_state("package-x-generic-symbolic", tr!("empty-installed-title"))
            .description(tr!("empty-installed-body"))
            .into();
    }

    if installed_items.len() > LAZY_LIST_THRESHOLD {
        struct InstalledRowData {
            entry: Arc<AppEntry>,
            origin: OriginInfo,
            show_full_origin: bool,
            active_job: Option<ActiveJob>,
        }
        let owned: Rc<Vec<InstalledRowData>> = Rc::new(
            installed_items
                .into_iter()
                .map(|(entry, origin, show_full_origin)| InstalledRowData {
                    active_job: if data.jobs_by_target.is_empty() {
                        None
                    } else {
                        data.jobs_by_target.get(&origin.key.stable_id()).cloned()
                    },
                    entry: Arc::clone(entry),
                    origin: origin.clone(),
                    show_full_origin,
                })
                .collect(),
        );
        let count = owned.len();
        let list = boxed_lazy_list(count, 62.0, move |index| {
            let item = &owned[index];
            installed_origin_row(
                &item.entry,
                &item.origin,
                item.show_full_origin,
                item.active_job.as_ref(),
            )
        });
        return section(tr!("installed-applications")).content(list).into();
    }

    let rows: Vec<View<Message>> = installed_items
        .into_iter()
        .map(|(entry, origin, multi)| {
            let active_job = if data.jobs_by_target.is_empty() {
                None
            } else {
                data.jobs_by_target.get(&origin.key.stable_id())
            };
            installed_origin_row(entry, origin, multi, active_job)
        })
        .collect();
    section(tr!("installed-applications")).rows(rows).into()
}

const fn matches_origin_filter(origin: &OriginInfo, filter: SourceFilter) -> bool {
    match filter {
        SourceFilter::Flatpak => matches!(origin.key.source_kind(), SourceKind::Flatpak),
        SourceFilter::Native => matches!(origin.key.source_kind(), SourceKind::Native),
        SourceFilter::All | SourceFilter::Installed => true,
    }
}

fn installed_origin_row(
    entry: &AppEntry,
    origin: &OriginInfo,
    show_full_origin: bool,
    active_job: Option<&ActiveJob>,
) -> View<Message> {
    if let Some(job) = active_job {
        return job_progress_row(job);
    }

    let source = if show_full_origin {
        origin.display_label.clone()
    } else {
        source_kind_label(origin.key.source_kind())
    };
    let subtitle = match origin.installed_version.as_deref() {
        Some(version) => format!("{version} · {source}"),
        None => source,
    };

    let remove_btn = button(tr!("action-uninstall"))
        .small()
        .on_press(Message::RequestRemove {
            app_id: Some(entry.id.clone()),
            app_name: entry.name.clone(),
            origin: origin.key.clone(),
        });

    list_row(entry.name.clone())
        .subtitle(subtitle)
        .prefix(app_icon_view(&entry.icon, 40.0))
        .suffix(remove_btn)
        .on_press(Message::OpenApp(entry.id.clone()))
        .into()
}

fn build_runtimes_section(data: &RuntimesKey) -> View<Message> {
    let mut rows: Vec<View<Message>> = Vec::with_capacity(data.runtimes.len() + 1);
    let unused_count = data.runtimes.iter().filter(|rt| rt.unused).count();
    let unused_bytes: u64 = data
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
                    .enabled(!data.removing_unused)
                    .on_press(Message::RemoveUnusedRuntimes),
            );
        rows.push(cleanup_row.into());
    }

    for runtime in &data.runtimes {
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

    let summary_sub = tr!("runtimes-summary", count = data.runtimes.len() as u64);
    let expander = expander_row(tr!("installed-runtimes"), rows)
        .subtitle(summary_sub)
        .prefix(icon("application-x-addon-symbolic", 20.0));

    card_list([expander]).into()
}
