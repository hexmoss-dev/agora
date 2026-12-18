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
    model::{BackendAvailability, OfflineUpdateState},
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

    if let Some(overlay_view) = build_modal(app) {
        body = body.over([overlay_view]);
    }

    body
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
    let content = if searching {
        search::view(app)
    } else if app.loading {
        widgets::loading_view(tr!("loading-catalog"))
    } else {
        match app.active_tab {
            RootTab::Explore => explore::view(app, cx),
            RootTab::Installed => installed::view(app),
            RootTab::Updates => updates::view(app),
        }
    };

    let search_btn =
        icon_button("system-search-symbolic", tr!("action-search")).on_press(Message::ToggleSearch);

    let mut page = Page::scrolled(content)
        .key(("root", app.active_tab.index(), searching))
        .title(root_title)
        .middle(switcher)
        .leading(search_btn);

    if let Some(pinned) = build_pinned_bars(app) {
        page = page.pinned(pinned);
    }

    if app.active_tab == RootTab::Updates && !searching {
        let refresh_btn = icon_button("view-refresh-symbolic", tr!("action-check-updates"))
            .enabled(!app.checking_updates && app.network_online)
            .on_press(Message::RefreshUpdates);
        page = page.action(refresh_btn);
    }

    page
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

    if !app.availability_banner_dismissed {
        let notice = match (&app.native_availability, &app.flatpak_availability) {
            (BackendAvailability::Unavailable(_), BackendAvailability::Unavailable(_)) => {
                Some(tr!("banner-no-backends"))
            }
            (BackendAvailability::Unavailable(_), BackendAvailability::Available) => {
                Some(tr!("banner-native-unavailable"))
            }
            (BackendAvailability::Available, BackendAvailability::Unavailable(_)) => {
                Some(tr!("banner-flatpak-unavailable"))
            }
            (BackendAvailability::Available, BackendAvailability::Available) => None,
        };
        if let Some(text) = notice {
            bars.push(
                banner(text)
                    .on_dismiss(Message::DismissAvailabilityBanner)
                    .margin(Insets::xy(16.0, 4.0))
                    .into(),
            );
        }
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
        } => Some(build_uninstall_alert(impact, *delete_data)),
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

fn build_uninstall_alert(impact: &crate::model::RemovalImpact, delete_data: bool) -> View<Message> {
    let body = if impact.dependent_packages.is_empty() {
        tr!("alert-uninstall-body")
    } else {
        tr!(
            "alert-uninstall-dependents",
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
