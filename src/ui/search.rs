use std::{collections::HashMap, sync::Arc};

use meridian_style::DIM;
use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    model::{
        ActiveJob, AppEntry, FlatpakScope, MAX_SEARCH_SYSTEM_PACKAGES, SourceFilter, SourceKind,
        SystemPackage,
    },
    tr,
    ui::widgets::{
        app_icon_view, boxed_lazy_list, job_progress_row, source_filter_bar, source_kind_label,
    },
};

const LAZY_LIST_THRESHOLD: usize = 24;

struct SearchMemoKey {
    search_rev: u64,
    jobs_rev: u64,
    filter: SourceFilter,
    flatpak_available: bool,
    native_available: bool,
    show_system_packages: bool,
    system_search_loading: bool,
    preferred: SourceKind,
    preferred_scope: FlatpakScope,
    network_online: bool,
    matched_apps: Arc<[Arc<AppEntry>]>,
    system_packages: Arc<[SystemPackage]>,
    active_jobs: Arc<[ActiveJob]>,
}

impl PartialEq for SearchMemoKey {
    fn eq(&self, other: &Self) -> bool {
        self.search_rev == other.search_rev
            && self.jobs_rev == other.jobs_rev
            && self.filter == other.filter
            && self.flatpak_available == other.flatpak_available
            && self.native_available == other.native_available
            && self.show_system_packages == other.show_system_packages
            && self.system_search_loading == other.system_search_loading
            && self.preferred == other.preferred
            && self.preferred_scope == other.preferred_scope
            && self.network_online == other.network_online
    }
}

pub fn view(app: &Agora) -> View<Message> {
    memo(
        SearchMemoKey {
            search_rev: app.search_rev(),
            jobs_rev: app.jobs_rev(),
            filter: app.search_filter,
            flatpak_available: app.flatpak_availability.is_available(),
            native_available: app.native_availability.is_available(),
            show_system_packages: app.prefs.show_system_packages,
            system_search_loading: app.system_search_loading,
            preferred: SourceKind::from(app.prefs.preferred_source),
            preferred_scope: FlatpakScope::from(app.prefs.flatpak_scope),
            network_online: app.network_online,
            matched_apps: app.matched_apps_arc(),
            system_packages: app.system_search_results_arc(),
            active_jobs: app.active_jobs_arc(),
        },
        build_search_view,
    )
}

fn build_search_view(data: &SearchMemoKey) -> View<Message> {
    let show_source_badge = data.flatpak_available && data.native_available;
    let system_packages: Vec<&SystemPackage> = if !data.show_system_packages
        || !data.native_available
        || data.filter == SourceFilter::Flatpak
    {
        Vec::new()
    } else {
        let filter_installed = data.filter == SourceFilter::Installed;
        data.system_packages
            .iter()
            .filter(|pkg| !filter_installed || pkg.installed)
            .take(MAX_SEARCH_SYSTEM_PACKAGES)
            .collect()
    };

    let mut page_sections: Vec<View<Message>> = vec![source_filter_bar(
        data.filter,
        data.flatpak_available,
        data.native_available,
        true,
        Message::SetSearchFilter,
    )];

    let system_loading = data.system_search_loading
        && data.show_system_packages
        && data.native_available
        && data.filter != SourceFilter::Flatpak;

    if data.matched_apps.is_empty() && system_packages.is_empty() && !system_loading {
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

    if !data.matched_apps.is_empty() {
        page_sections.push(apps_section(
            &data.matched_apps,
            data.preferred,
            data.preferred_scope,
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
        page_sections.push(system_packages_section(
            &data.active_jobs,
            data.network_online,
            &system_packages,
        ));
    }

    sections(page_sections)
        .margin(Insets {
            top: 8.0,
            ..Insets::default()
        })
        .into()
}

fn apps_section(
    matched_apps: &Arc<[Arc<AppEntry>]>,
    preferred: SourceKind,
    preferred_scope: FlatpakScope,
    show_source_badge: bool,
) -> View<Message> {
    if matched_apps.len() > LAZY_LIST_THRESHOLD {
        let owned = Arc::clone(matched_apps);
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

fn system_packages_section(
    active_jobs: &[ActiveJob],
    online: bool,
    system_packages: &[&SystemPackage],
) -> View<Message> {
    let jobs_by_target: HashMap<&str, &ActiveJob> = active_jobs
        .iter()
        .map(|job| (job.target_key.as_str(), job))
        .collect();
    if system_packages.len() > LAZY_LIST_THRESHOLD {
        let owned: Arc<[(SystemPackage, Option<ActiveJob>)]> = system_packages
            .iter()
            .map(|pkg| {
                let job = if jobs_by_target.is_empty() {
                    None
                } else {
                    jobs_by_target
                        .get(pkg.origin_key().stable_id().as_str())
                        .copied()
                        .cloned()
                };
                ((*pkg).clone(), job)
            })
            .collect::<Vec<_>>()
            .into();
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
            let job = if jobs_by_target.is_empty() {
                None
            } else {
                jobs_by_target
                    .get(pkg.origin_key().stable_id().as_str())
                    .copied()
            };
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
