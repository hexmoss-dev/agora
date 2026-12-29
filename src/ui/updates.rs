use std::{collections::HashMap, sync::Arc};

use meridian_style::DIM;
use meridian_toolkit::{paint, prelude::*};

use crate::{
    app::{Agora, Message},
    format::{format_bytes, format_version_change},
    model::{ActiveJob, OfflineUpdateState, PendingUpdate},
    tr,
    ui::widgets::{app_icon_view, job_progress_row, loading_view, source_kind_label},
};

struct UpdatesMemoKey {
    updates_rev: u64,
    jobs_rev: u64,
    checking_updates: bool,
    updates_check_failed: bool,
    network_online: bool,
    native_offline_updates: bool,
    clock_24h: bool,
    offline_prepared: bool,
    last_checked_epoch: Option<i64>,
    updates: Arc<[PendingUpdate]>,
    active_jobs: Arc<[ActiveJob]>,
}

impl PartialEq for UpdatesMemoKey {
    fn eq(&self, other: &Self) -> bool {
        self.updates_rev == other.updates_rev
            && self.jobs_rev == other.jobs_rev
            && self.checking_updates == other.checking_updates
            && self.updates_check_failed == other.updates_check_failed
            && self.network_online == other.network_online
            && self.native_offline_updates == other.native_offline_updates
            && self.clock_24h == other.clock_24h
            && self.offline_prepared == other.offline_prepared
            && self.last_checked_epoch == other.last_checked_epoch
    }
}

pub fn view(app: &Agora, cx: &Context) -> View<Message> {
    let key = UpdatesMemoKey {
        updates_rev: app.updates_rev(),
        jobs_rev: app.jobs_rev(),
        checking_updates: app.checking_updates,
        updates_check_failed: app.updates_check_failed,
        network_online: app.network_online,
        native_offline_updates: app.prefs.native_offline_updates,
        clock_24h: cx.clock_24h(),
        offline_prepared: matches!(app.offline_state, OfflineUpdateState::Prepared { .. }),
        last_checked_epoch: app.last_checked_epoch,
        updates: Arc::clone(&app.updates),
        active_jobs: app.active_jobs_arc(),
    };
    memo(key, build_updates_view)
}

fn build_updates_view(data: &UpdatesMemoKey) -> View<Message> {
    if data.updates.is_empty() && data.active_jobs.is_empty() {
        if data.checking_updates {
            return loading_view(tr!("updates-checking"));
        }
        if data.updates_check_failed {
            return check_failed_view(data);
        }
        return up_to_date_view(data);
    }

    let mut page_sections: Vec<View<Message>> = Vec::with_capacity(4);
    page_sections.push(summary_header(data));

    if !data.active_jobs.is_empty() {
        let rows: Vec<View<Message>> = data.active_jobs.iter().map(job_progress_row).collect();
        page_sections.push(section(tr!("installed-active-jobs")).rows(rows).into());
    }

    let jobs_by_target: HashMap<&str, &ActiveJob> = data
        .active_jobs
        .iter()
        .map(|job| (job.target_key.as_str(), job))
        .collect();

    let app_updates: Vec<&PendingUpdate> = data
        .updates
        .iter()
        .filter(|update| update.is_app_update())
        .collect();
    let system_updates: Vec<&PendingUpdate> = data
        .updates
        .iter()
        .filter(|update| !update.is_app_update())
        .collect();

    if !app_updates.is_empty() {
        let rows: Vec<View<Message>> = app_updates
            .into_iter()
            .map(|update| app_update_row(data, &jobs_by_target, update))
            .collect();
        page_sections.push(section(tr!("updates-applications")).rows(rows).into());
    }

    if !system_updates.is_empty() {
        page_sections.push(system_updates_group(data, &system_updates));
    }

    sections(page_sections)
        .margin(Insets {
            top: 12.0,
            ..Insets::default()
        })
        .into()
}

fn check_failed_view(data: &UpdatesMemoKey) -> View<Message> {
    let mut state = empty_state("dialog-error-symbolic", tr!("updates-check-failed-title"))
        .description(tr!("updates-check-failed-body"));
    if data.network_online {
        state = state.action(tr!("action-check-updates"), Message::RefreshUpdates);
    }
    state.into()
}

fn up_to_date_view(data: &UpdatesMemoKey) -> View<Message> {
    let mut state = empty_state("emblem-ok-symbolic", tr!("updates-up-to-date-title")).description(
        last_checked_description(data.last_checked_epoch, data.clock_24h),
    );
    if data.network_online {
        state = state.action(tr!("action-check-updates"), Message::RefreshUpdates);
    }
    state.into()
}

pub(crate) struct UpdateReadiness<'a> {
    pub network_online: bool,
    pub checking_updates: bool,
    pub has_active_jobs: bool,
    pub offline_prepared: bool,
    pub updates: &'a [PendingUpdate],
}

impl UpdateReadiness<'_> {
    pub(crate) fn can_apply(&self) -> bool {
        let has_unprepared =
            !self.offline_prepared || self.updates.iter().any(PendingUpdate::is_app_update);
        self.network_online
            && !self.checking_updates
            && !self.has_active_jobs
            && !self.updates.is_empty()
            && has_unprepared
    }
}

fn summary_header(data: &UpdatesMemoKey) -> View<Message> {
    let count = data.updates.len();
    let total_bytes: u64 = data
        .updates
        .iter()
        .filter_map(|update| update.download_size)
        .sum();
    let busy = !data.active_jobs.is_empty();
    let can_update = UpdateReadiness {
        network_online: data.network_online,
        checking_updates: data.checking_updates,
        has_active_jobs: busy,
        offline_prepared: data.offline_prepared,
        updates: &data.updates,
    }
    .can_apply();

    let subtitle = if !data.network_online {
        tr!("updates-disabled-offline")
    } else if data.checking_updates {
        tr!("updates-checking")
    } else if busy {
        tr!("updates-in-progress")
    } else if total_bytes > 0 {
        tr!(
            "updates-summary-size",
            count = count as u64,
            size = format_bytes(total_bytes)
        )
    } else {
        tr!("updates-summary-count", count = count as u64)
    };

    let update_all_btn = button(tr!("action-update-all"))
        .suggested()
        .enabled(can_update)
        .on_press(Message::UpdateAll);

    let row_view = list_row(tr!("updates-available-heading"))
        .subtitle(subtitle)
        .suffix(update_all_btn);
    card_list([row_view]).into()
}

fn app_update_row(
    data: &UpdatesMemoKey,
    jobs_by_target: &HashMap<&str, &ActiveJob>,
    update: &PendingUpdate,
) -> View<Message> {
    if !jobs_by_target.is_empty()
        && let Some(job) = jobs_by_target.get(update.origin.stable_id().as_str())
    {
        return job_progress_row(job);
    }

    let version_text = format_version_change(update.old_version.as_deref(), &update.new_version);
    let source = source_kind_label(update.origin.source_kind());
    let size_part = update
        .download_size
        .map_or_else(String::new, |bytes| format!(" · {}", format_bytes(bytes)));
    let subtitle = format!("{version_text} · {source}{size_part}");

    let update_btn = button(tr!("action-update"))
        .small()
        .enabled(data.network_online && data.active_jobs.is_empty())
        .on_press(Message::UpdateItem(update.id.clone()));

    let mut row_view = list_row(update.name.clone())
        .subtitle(subtitle)
        .prefix(app_icon_view(&update.icon, 40.0));
    if update.is_security() {
        row_view = row_view.suffix(badge(tr!("badge-security"), BadgeKind::Warning));
    }
    row_view = row_view.suffix(update_btn);
    if let Some(app_id) = &update.app_id {
        row_view = row_view.on_press(Message::OpenApp(app_id.clone()));
    }
    if let Some(notes) = update
        .changelog
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        let note_view = label(notes.to_owned())
            .font(Font::SMALL)
            .color(Paint::Foreground(DIM))
            .wrap()
            .margin(Insets::xy(14.0, 10.0));
        return col![
            row_view,
            empty().min_size(0.0, 1.0).background(paint::LIST_SEPARATOR),
            expander_row(tr!("details-whats-new"), [note_view]),
        ]
        .into();
    }
    row_view.into()
}

fn system_updates_group(data: &UpdatesMemoKey, updates: &[&PendingUpdate]) -> View<Message> {
    let total_bytes: u64 = updates.iter().filter_map(|item| item.download_size).sum();
    let has_security = updates.iter().any(|item| item.is_security());
    let prepared = data.offline_prepared;

    let mut child_rows: Vec<View<Message>> = Vec::with_capacity(updates.len() + 1);
    let action_title = if prepared {
        tr!("updates-system-prepared-title")
    } else if data.native_offline_updates {
        tr!("updates-system-prepare-title")
    } else {
        tr!("updates-system-live-title")
    };
    let action_label = if prepared {
        tr!("action-restart-update")
    } else if data.native_offline_updates {
        tr!("action-download-prepare")
    } else {
        tr!("action-update-system")
    };
    let action_msg = if prepared {
        Message::RequestOfflineRestart
    } else {
        Message::UpdateSystemGroup
    };
    let action_reason = if prepared {
        tr!("updates-prepared-explain")
    } else if !data.network_online {
        tr!("updates-disabled-offline")
    } else if data.native_offline_updates {
        tr!("updates-offline-explain")
    } else {
        tr!("updates-live-explain")
    };

    let mut header_action = list_row(action_title).subtitle(action_reason).suffix(
        button(action_label)
            .small()
            .enabled((data.network_online || prepared) && data.active_jobs.is_empty())
            .on_press(action_msg),
    );
    if has_security {
        header_action =
            header_action.prefix(icon("security-high-symbolic", 18.0).color(paint::WARNING_TEXT));
    }
    child_rows.push(header_action.into());

    for item in updates {
        let versions = format_version_change(item.old_version.as_deref(), &item.new_version);
        let subtitle = if item.summary.is_empty() {
            versions
        } else {
            format!("{} · {versions}", item.summary)
        };
        let mut pkg_row = list_row(item.name.clone())
            .subtitle(subtitle)
            .prefix(icon("package-x-generic-symbolic", 16.0).color(Paint::Foreground(DIM)));
        if item.is_security() {
            pkg_row = pkg_row.suffix(badge(tr!("badge-security"), BadgeKind::Warning));
        }
        child_rows.push(pkg_row.into());
    }

    let summary_subtitle = if total_bytes > 0 {
        tr!(
            "updates-system-summary-size",
            count = updates.len() as u64,
            size = format_bytes(total_bytes)
        )
    } else {
        tr!("updates-system-summary", count = updates.len() as u64)
    };

    let expander = expander_row(tr!("updates-system-group"), child_rows)
        .subtitle(summary_subtitle)
        .prefix(icon("emblem-system-symbolic", 20.0));
    card_list([expander]).into()
}

fn last_checked_description(last_checked_epoch: Option<i64>, clock_24h: bool) -> String {
    match last_checked_epoch
        .and_then(|epoch| crate::format::format_epoch_timestamp(epoch, clock_24h))
    {
        Some(when) => tr!("updates-up-to-date-checked", when = when),
        None => tr!("updates-never-checked"),
    }
}
