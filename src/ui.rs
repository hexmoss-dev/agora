pub mod category;
pub mod details;
pub mod explore;
pub mod installed;
pub mod local_file;
pub mod preferences;
pub mod search;
pub mod sources;
pub mod updates;
pub mod widgets;

use meridian_toolkit::prelude::*;

use crate::{
    app::{ActiveModal, Agora, Message, PushedPage, RootTab},
    format::updates_tab_label,
    model::OfflineUpdateState,
    tr,
};

pub fn build_body(app: &Agora, cx: &Context) -> Body<Message> {
    let mut pages = vec![build_root_page(app, cx)];
    for pushed in &app.stack {
        pages.push(build_pushed_page(app, pushed, cx));
    }

    let menu = vec![vec![
        MenuItem::new(tr!("menu-software-sources"), Message::OpenSources),
        MenuItem::new(tr!("menu-preferences"), Message::OpenPreferences),
    ]];

    let mut body = Body::pages(pages, Message::PopTo)
        .menu(menu)
        .shortcut_in(
            tr!("shortcut-section-navigation"),
            tr!("shortcut-search"),
            "<Control>f",
            Message::ToggleSearch,
        )
        .shortcut_in(
            tr!("shortcut-section-navigation"),
            tr!("shortcut-refresh"),
            "<Control>r",
            Message::RefreshUpdates,
        )
        .shortcut("F5", Message::RefreshUpdates)
        .shortcut_in(
            tr!("shortcut-section-navigation"),
            tr!("shortcut-explore"),
            "<Control>1",
            Message::SelectTab(0),
        )
        .shortcut_in(
            tr!("shortcut-section-navigation"),
            tr!("shortcut-installed"),
            "<Control>2",
            Message::SelectTab(1),
        )
        .shortcut_in(
            tr!("shortcut-section-navigation"),
            tr!("shortcut-updates"),
            "<Control>3",
            Message::SelectTab(2),
        )
        .shortcut_in(
            tr!("shortcut-section-general"),
            tr!("shortcut-preferences"),
            "<Control>comma",
            Message::OpenPreferences,
        );

    if app.stack.is_empty() && app.search_open && app.modal == ActiveModal::None {
        body = body.shortcut("Escape", Message::EscapeSearch);
    }

    if matches!(app.modal, ActiveModal::Lightbox { .. }) {
        body = body
            .shortcut("Left", Message::StepLightbox(-1))
            .shortcut("Right", Message::StepLightbox(1));
    }

    if let Some(overlay_view) = build_modal(app) {
        body = body.over([overlay_view]);
    }

    body
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum RootPane {
    Loading,
    Explore,
    Installed,
    Updates,
    Search,
}

fn build_root_page(app: &Agora, cx: &Context) -> Page<Message> {
    let switcher = view_switcher(
        [
            tr!("tab-explore"),
            tr!("tab-installed"),
            updates_tab_label(app.updates.len()),
        ],
        app.active_tab.index(),
        Message::SelectTab,
    );
    let root_title = match app.active_tab {
        RootTab::Explore => tr!("tab-explore"),
        RootTab::Installed => tr!("tab-installed"),
        RootTab::Updates => tr!("tab-updates"),
    };
    let searching = app.search_open && !app.search_query.trim().is_empty();
    let body = build_root_body(app, cx, searching);

    let search_btn = icon_button("system-search-symbolic", tr!("action-search"))
        .active(app.search_open)
        .on_press(Message::ToggleSearch);

    let mut page = Page::new(body)
        .under_toolbar()
        .key("root")
        .title(root_title)
        .middle(switcher)
        .leading(search_btn);

    if app.active_tab == RootTab::Updates && !searching {
        let refresh_btn = icon_button("view-refresh-symbolic", tr!("action-check-updates"))
            .enabled(!app.checking_updates && app.network_online)
            .on_press(Message::RefreshUpdates);
        page = page.action(refresh_btn);
    }

    page
}

fn build_root_body(app: &Agora, cx: &Context, searching: bool) -> View<Message> {
    let active_pane = if searching {
        RootPane::Search
    } else if app.loading {
        RootPane::Loading
    } else {
        match app.active_tab {
            RootTab::Explore => RootPane::Explore,
            RootTab::Installed => RootPane::Installed,
            RootTab::Updates => RootPane::Updates,
        }
    };
    let corner_scale = cx.style().corner_scale;
    let top_inset = meridian_toolkit::toolbar_height(corner_scale);
    let bottom_inset = if cx.narrow() {
        narrow_bottom_clearance(corner_scale)
    } else {
        0.0
    };
    let pinned = build_pinned_bars(app).map(|bars| {
        bars.margin(Insets {
            top: top_inset,
            ..Insets::default()
        })
        .key("root-pinned")
    });
    let scroll_top = if pinned.is_some() { 0.0 } else { top_inset };
    let wrap_scroll = |content: View<Message>, pane: RootPane| -> View<Message> {
        scroll(Axis::Down, col![content])
            .scroll_insets(scroll_top, bottom_inset)
            .expand()
            .key(pane)
            .into()
    };
    let search_content = if searching {
        search::view(app)
    } else {
        empty()
    };
    let tab_stack = stack(
        active_pane,
        [
            widgets::loading_view(tr!("loading-catalog"))
                .margin(Insets {
                    top: scroll_top,
                    bottom: bottom_inset,
                    ..Insets::default()
                })
                .key(RootPane::Loading),
            wrap_scroll(explore::view(app, cx), RootPane::Explore),
            wrap_scroll(installed::view(app), RootPane::Installed),
            wrap_scroll(updates::view(app, cx), RootPane::Updates),
            wrap_scroll(search_content, RootPane::Search),
        ],
    )
    .crossfade(Spring::QUICK)
    .expand();
    col![..pinned, tab_stack].expand().into()
}

fn build_pinned_bars(app: &Agora) -> Option<View<Message>> {
    let mut bars: Vec<View<Message>> = Vec::new();

    if app.search_open {
        let entry = search_entry(
            &app.search_query,
            tr!("search-placeholder"),
            Message::SearchInput,
        )
        .autofocus()
        .key("agora-search");
        bars.push(search_bar(true, entry));
    }

    if !app.network_online {
        bars.push(
            banner(tr!("banner-offline"))
                .warning()
                .margin(Insets::xy(16.0, 4.0))
                .into(),
        );
    }

    if let Some(error) = &app.error_banner {
        bars.push(
            banner(error.clone())
                .error()
                .on_dismiss(Message::DismissErrorBanner)
                .margin(Insets::xy(16.0, 4.0))
                .into(),
        );
    }

    match &app.offline_state {
        OfflineUpdateState::Prepared { count } => {
            bars.push(
                banner(tr!("banner-offline-ready", count = *count as u64))
                    .action(tr!("action-restart-update"), Message::RequestOfflineRestart)
                    .margin(Insets::xy(16.0, 4.0))
                    .into(),
            );
        }
        OfflineUpdateState::CompletedSuccess => {
            bars.push(
                banner(tr!("banner-offline-completed"))
                    .success()
                    .on_dismiss(Message::DismissOfflineResult)
                    .margin(Insets::xy(16.0, 4.0))
                    .into(),
            );
        }
        OfflineUpdateState::CompletedError(detail) => {
            bars.push(
                banner(tr!("banner-offline-failed", detail = detail.as_str()))
                    .error()
                    .on_dismiss(Message::DismissOfflineResult)
                    .margin(Insets::xy(16.0, 4.0))
                    .into(),
            );
        }
        OfflineUpdateState::None => {}
    }

    if bars.is_empty() {
        None
    } else {
        Some(column(bars).spacing(4.0).into())
    }
}

fn build_pushed_page(app: &Agora, pushed: &PushedPage, cx: &Context) -> Page<Message> {
    match pushed {
        PushedPage::Category { category, filter } => category::page(app, *category, *filter, cx),
        PushedPage::AppDetails {
            app_id,
            selected_origin,
            screenshot_index,
        } => details::page(app, app_id, selected_origin.as_ref(), *screenshot_index, cx),
        PushedPage::LocalFile {
            info,
            flatpak_scope,
        } => local_file::page(app, info, *flatpak_scope),
    }
}

fn build_modal(app: &Agora) -> Option<View<Message>> {
    match &app.modal {
        ActiveModal::None => None,
        ActiveModal::Sources => Some(sources::dialog_view(app)),
        ActiveModal::AddRemote {
            name,
            url,
            scope,
            error,
        } => Some(sources::add_remote_dialog(
            name,
            url,
            *scope,
            error.as_deref(),
        )),
        ActiveModal::Preferences => Some(preferences::dialog_view(app)),
        ActiveModal::ConfirmUninstall {
            impact,
            delete_data,
        } => Some(build_uninstall_alert(app, impact, *delete_data)),
        ActiveModal::ConfirmRemoveRemote { name, .. } => Some(
            alert(tr!("alert-remove-remote-title", name = name.as_str()))
                .body(tr!("alert-remove-remote-body"))
                .answer(tr!("action-cancel"), Answer::Plain, Message::OpenSources)
                .answer(
                    tr!("action-remove"),
                    Answer::Destructive,
                    Message::ConfirmRemoveRemote,
                )
                .into(),
        ),
        ActiveModal::ConfirmOfflineRestart { count } => Some(
            alert(tr!("alert-restart-title"))
                .body(tr!("alert-restart-body", count = *count as u64))
                .answer(tr!("action-cancel"), Answer::Plain, Message::CloseModal)
                .answer(
                    tr!("action-restart"),
                    Answer::Suggested,
                    Message::ConfirmOfflineRestart,
                )
                .into(),
        ),
        ActiveModal::Lightbox { app_id, index } => details::lightbox_view(app, app_id, *index),
    }
}

fn build_uninstall_alert(
    app: &Agora,
    impact: &crate::model::RemovalImpact,
    delete_data: bool,
) -> View<Message> {
    let source = app.origin_display_label(impact.app_id.as_ref(), &impact.origin);
    let body = if impact.dependent_packages.is_empty() {
        tr!("alert-uninstall-body-source", source = source)
    } else {
        tr!(
            "alert-uninstall-dependents-source",
            source = source,
            packages = impact.dependent_packages.join(", ")
        )
    };

    let mut prompt = alert(tr!(
        "alert-uninstall-title",
        name = impact.app_name.as_str()
    ))
    .body(body);

    if impact.origin.source_kind() == crate::model::SourceKind::Flatpak {
        let toggle_row = row![
            check(delete_data),
            label(tr!("uninstall-delete-data"))
                .wrap()
                .align(Align::Start, Align::Center)
                .expand_width(),
        ]
        .spacing(10.0)
        .align(Align::Fill, Align::Center)
        .on_press(Message::ToggleDeleteData(!delete_data));
        prompt = prompt.content(toggle_row);
    }

    prompt
        .answer(tr!("action-cancel"), Answer::Plain, Message::CloseModal)
        .answer(
            tr!("action-uninstall"),
            Answer::Destructive,
            Message::ConfirmRemove,
        )
        .into()
}

const WINDOW_INSET: f32 = 5.0;
const BOTTOM_BAR_INSET: f32 = 12.0;

fn narrow_bottom_clearance(corner_scale: f32) -> f32 {
    let top_inset = meridian_toolkit::toolbar_height(corner_scale);
    let window_inset = (WINDOW_INSET * corner_scale.max(0.5)).round();
    top_inset + 2.0 * (BOTTOM_BAR_INSET - window_inset).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::narrow_bottom_clearance;

    #[test]
    fn narrow_bottom_clearance_tracks_corner_scale() {
        let default_clearance = narrow_bottom_clearance(1.0);
        let default_toolbar = meridian_toolkit::toolbar_height(1.0);
        assert!(
            (default_clearance - (default_toolbar + 14.0)).abs() < f32::EPSILON,
            "default clearance {default_clearance} should exceed toolbar {default_toolbar} by 14 px"
        );

        let large_clearance = narrow_bottom_clearance(3.0);
        let large_toolbar = meridian_toolkit::toolbar_height(3.0);
        assert!(
            (large_clearance - large_toolbar).abs() < f32::EPSILON,
            "large corner scale clearance {large_clearance} should match toolbar {large_toolbar}"
        );
    }
}
