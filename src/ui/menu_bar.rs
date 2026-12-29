//! Global menu bar definition for Agora windows, published over
//! `meridian-app-menu-v1` and folded into the in-window menu when no panel
//! host is active.

use meridian_toolkit::{MenuItem, TopMenu};

use crate::{
    app::{Agora, Message, PushedPage, RootTab},
    model::{OfflineUpdateState, SourceFilter},
    tr,
    ui::{updates, widgets::category_title},
};

pub(super) fn app_menu_preferences() -> MenuItem<Message> {
    MenuItem::new(tr!("menu-preferences"), Message::OpenPreferences).shortcut("<Control>comma")
}

pub(super) fn build(app: &Agora) -> Vec<TopMenu<Message>> {
    vec![packages_menu(app), view_menu(app), go_menu(app)]
}

fn packages_menu(app: &Agora) -> TopMenu<Message> {
    let offline_prepared = matches!(app.offline_state, OfflineUpdateState::Prepared { .. });
    let can_update = updates::UpdateReadiness {
        network_online: app.network_online,
        checking_updates: app.checking_updates,
        has_active_jobs: app.has_active_jobs(),
        offline_prepared,
        updates: &app.updates,
    }
    .can_apply();
    TopMenu::new(
        tr!("menu-packages"),
        [
            vec![
                MenuItem::new(tr!("action-check-updates"), Message::RefreshUpdates)
                    .shortcut("<Control>r")
                    .enabled(!app.checking_updates && app.network_online),
                MenuItem::new(tr!("action-update-all"), Message::UpdateAll).enabled(can_update),
                MenuItem::new(tr!("action-restart-update"), Message::RequestOfflineRestart)
                    .enabled(offline_prepared),
            ],
            vec![
                MenuItem::new(
                    tr!("menu-remove-unused-runtimes"),
                    Message::RequestRemoveUnusedRuntimes,
                )
                .enabled(app.has_unused_runtimes() && !app.is_removing_unused()),
            ],
            vec![
                MenuItem::new(tr!("menu-software-sources"), Message::OpenSources),
                MenuItem::new(tr!("action-add-remote"), Message::OpenAddRemote)
                    .enabled(app.flatpak_availability.is_available()),
            ],
        ],
    )
    .mnemonic('p')
}

fn view_menu(app: &Agora) -> TopMenu<Message> {
    TopMenu::new(
        tr!("menu-view"),
        [
            vec![
                MenuItem::new(tr!("action-search"), Message::ToggleSearch)
                    .checked(app.search_open)
                    .shortcut("<Control>f"),
                MenuItem::new(tr!("action-clear-search"), Message::ClearSearch)
                    .enabled(!app.search_query.is_empty()),
            ],
            vec![
                source_filter_submenu(app),
                MenuItem::new(
                    tr!("pref-show-system-packages"),
                    Message::SetShowSystemPackages(!app.prefs.show_system_packages),
                )
                .checked(app.prefs.show_system_packages)
                .enabled(app.native_availability.is_available()),
            ],
        ],
    )
    .mnemonic('v')
}

fn source_filter_submenu(app: &Agora) -> MenuItem<Message> {
    let searching = app.search_open && !app.search_query.trim().is_empty();
    let items = if searching {
        build_filter_items(
            app.search_filter,
            tr!("filter-all"),
            app.flatpak_availability.is_available(),
            app.native_availability.is_available(),
            true,
            Message::SetSearchFilter,
        )
    } else if let Some(PushedPage::Category { filter, .. }) = app.stack.last()
        && app.has_multiple_sources()
    {
        build_filter_items(
            *filter,
            tr!("filter-all-sources"),
            true,
            true,
            false,
            Message::SetCategoryFilter,
        )
    } else if app.stack.is_empty()
        && app.active_tab == RootTab::Installed
        && app.has_multiple_sources()
    {
        build_filter_items(
            app.installed_filter,
            tr!("filter-all"),
            true,
            true,
            false,
            Message::SetInstalledFilter,
        )
    } else {
        return MenuItem::submenu(
            tr!("menu-source-filter"),
            Vec::<Vec<MenuItem<Message>>>::new(),
        )
        .enabled(false);
    };
    MenuItem::submenu(tr!("menu-source-filter"), [items])
}

fn build_filter_items(
    current: SourceFilter,
    all_label: String,
    include_flatpak: bool,
    include_native: bool,
    include_installed: bool,
    on_select: fn(SourceFilter) -> Message,
) -> Vec<MenuItem<Message>> {
    let mut items = vec![
        MenuItem::new(all_label, on_select(SourceFilter::All)).radio(current == SourceFilter::All),
    ];
    if include_flatpak {
        items.push(
            MenuItem::new(tr!("source-flatpak"), on_select(SourceFilter::Flatpak))
                .radio(current == SourceFilter::Flatpak),
        );
    }
    if include_native {
        items.push(
            MenuItem::new(tr!("source-native"), on_select(SourceFilter::Native))
                .radio(current == SourceFilter::Native),
        );
    }
    if include_installed {
        items.push(
            MenuItem::new(tr!("filter-installed"), on_select(SourceFilter::Installed))
                .radio(current == SourceFilter::Installed),
        );
    }
    items
}

fn go_menu(app: &Agora) -> TopMenu<Message> {
    TopMenu::new(
        tr!("menu-go"),
        [
            vec![
                MenuItem::new(tr!("menu-back"), Message::PopTo(app.stack.len()))
                    .shortcut("<Alt>Left")
                    .enabled(!app.stack.is_empty()),
            ],
            vec![
                MenuItem::new(tr!("tab-explore"), Message::SelectTab(0))
                    .radio(app.active_tab == RootTab::Explore)
                    .shortcut("<Control>1"),
                MenuItem::new(tr!("tab-installed"), Message::SelectTab(1))
                    .radio(app.active_tab == RootTab::Installed)
                    .shortcut("<Control>2"),
                MenuItem::new(tr!("tab-updates"), Message::SelectTab(2))
                    .radio(app.active_tab == RootTab::Updates)
                    .shortcut("<Control>3"),
            ],
            vec![categories_submenu(app)],
        ],
    )
    .mnemonic('g')
}

fn categories_submenu(app: &Agora) -> MenuItem<Message> {
    let items: Vec<MenuItem<Message>> = app
        .categories_with_apps()
        .iter()
        .map(|&(category, _)| {
            MenuItem::new(category_title(category), Message::OpenCategory(category))
        })
        .collect();
    let enabled = !items.is_empty();
    MenuItem::submenu(tr!("explore-categories"), [items]).enabled(enabled)
}

#[cfg(test)]
mod tests;
