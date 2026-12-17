use meridian_style::DIM;
use meridian_toolkit::{paint, prelude::*};

use crate::{
    app::{Agora, Message},
    format::{format_bytes, format_version_change},
    model::{OfflineUpdateState, PendingUpdate},
    tr,
    ui::widgets::{app_icon_view, job_progress_row, source_kind_label},
};

pub fn view(app: &Agora) -> View<Message> {
    if app.updates.is_empty() && !app.checking_updates && app.jobs.is_empty() {
        return up_to_date_view(app);
    }

    let mut page_sections: Vec<View<Message>> = Vec::new();
    page_sections.push(summary_header(app));

    let active_jobs = app.active_jobs_sorted();
    if !active_jobs.is_empty() {
        let rows: Vec<View<Message>> = active_jobs.into_iter().map(job_progress_row).collect();
        page_sections.push(section(tr!("installed-active-jobs")).rows(rows).into());
    }

    let app_updates: Vec<&PendingUpdate> = app
        .updates
        .iter()
        .filter(|update| update.is_app_update())
        .collect();
    let system_updates: Vec<&PendingUpdate> = app
        .updates
        .iter()
        .filter(|update| !update.is_app_update())
        .collect();

    if !app_updates.is_empty() {
        let rows: Vec<View<Message>> = app_updates
            .into_iter()
            .map(|update| app_update_row(app, update))
            .collect();
        page_sections.push(section(tr!("updates-applications")).rows(rows).into());
    }

    if !system_updates.is_empty() {
        page_sections.push(system_updates_group(app, &system_updates));
    }

    sections(page_sections)
        .margin(Insets {
            top: 12.0,
            ..Insets::default()
        })
        .into()
}

fn up_to_date_view(app: &Agora) -> View<Message> {
    let mut state = empty_state("emblem-ok-symbolic", tr!("updates-up-to-date-title"))
        .description(last_checked_description(app));
    if app.network_online {
        state = state.action(tr!("action-check-updates"), Message::RefreshUpdates);
    }
    state.into()
}

fn summary_header(app: &Agora) -> View<Message> {
    let count = app.updates.len();
    let total_bytes: u64 = app
        .updates
        .iter()
        .filter_map(|update| update.download_size)
        .sum();
    let busy = !app.jobs.is_empty();
    let can_update = app.network_online && !app.checking_updates && !busy && count > 0;

    let subtitle = if !app.network_online {
        tr!("updates-disabled-offline")
    } else if app.checking_updates {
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

fn app_update_row(app: &Agora, update: &PendingUpdate) -> View<Message> {
    if let Some(job) = app.job_for_target(&update.origin.stable_id()) {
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
        .enabled(app.network_online && app.jobs.is_empty())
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

fn system_updates_group(app: &Agora, updates: &[&PendingUpdate]) -> View<Message> {
    let total_bytes: u64 = updates.iter().filter_map(|item| item.download_size).sum();
    let has_security = updates.iter().any(|item| item.is_security());
    let prepared = matches!(app.offline_state, OfflineUpdateState::Prepared { .. });

    let mut child_rows: Vec<View<Message>> = Vec::with_capacity(updates.len() + 1);
    let action_label = if prepared {
        tr!("action-restart-update")
    } else if app.prefs.native_offline_updates {
        tr!("action-download-prepare")
    } else {
        tr!("action-update-system")
    };
    let action_msg = if prepared {
        Message::RequestOfflineRestart
    } else {
        Message::UpdateSystemGroup
    };
    let action_reason = if !app.network_online && !prepared {
        tr!("updates-disabled-offline")
    } else if app.prefs.native_offline_updates {
        tr!("updates-offline-explain")
    } else {
        tr!("updates-live-explain")
    };

    let mut header_action = list_row(action_label.clone())
        .subtitle(action_reason)
        .suffix(
            button(action_label)
                .small()
                .enabled((app.network_online || prepared) && app.jobs.is_empty())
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

fn last_checked_description(app: &Agora) -> String {
    match app
        .last_checked_epoch
        .and_then(crate::format::format_epoch_timestamp)
    {
        Some(when) => tr!("updates-up-to-date-checked", when = when),
        None => tr!("updates-never-checked"),
    }
}
