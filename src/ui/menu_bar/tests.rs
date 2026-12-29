use meridian_toolkit::{About, Role, settings::Settings, testing::AppDriver};

use crate::{
    app::{ActiveModal, Agora, Message, PushedPage, RootTab},
    backend::{
        BackendEvent,
        fake::{FakeConfig, spawn_fake_backend},
    },
    model::{BackendAvailability, Category, OfflineUpdateState, SourceFilter},
    tr,
};

fn driven_menu_app(config: FakeConfig) -> (AppDriver<Agora>, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temp settings dir");
    let settings = Settings::in_folder(dir.path());
    let about = About::default().name(tr!("app-title"));
    let mut driver = AppDriver::with_about(about, 1040.0, 720.0, move |sender| {
        let backend = spawn_fake_backend(config);
        Agora::new(sender, None, backend, settings)
    });
    driver.run_until("catalog loads", |d| d.with(|app| !app.is_loading()));
    (driver, dir)
}

fn find_item(
    driver: &AppDriver<Agora>,
    menu_label: &str,
    item_label: &str,
) -> (u32, bool, String, Option<String>, String) {
    let snapshot = driver.app_menu_snapshot().expect("global menu snapshot");
    let menu = snapshot
        .menus
        .iter()
        .find(|m| m.label == menu_label)
        .unwrap_or_else(|| panic!("menu {menu_label:?} missing"));
    let item = menu
        .items
        .iter()
        .find(|i| i.label == item_label)
        .unwrap_or_else(|| panic!("item {item_label:?} missing in {menu_label:?}"));
    (
        item.id,
        item.enabled,
        format!("{:?}", item.toggle),
        item.accelerator.clone(),
        format!("{:?}", item.kind),
    )
}

#[test]
fn snapshot_publishes_app_menu_and_three_top_menus_with_mnemonics() {
    let (driver, _dir) = driven_menu_app(FakeConfig::default());
    let snapshot = driver.app_menu_snapshot().expect("global menu snapshot");

    let headers: Vec<(&str, Option<char>)> = snapshot
        .menus
        .iter()
        .map(|menu| (menu.label.as_str(), menu.mnemonic))
        .collect();
    let expected = [
        (tr!("app-title"), None),
        (tr!("menu-packages"), Some('p')),
        (tr!("menu-view"), Some('v')),
        (tr!("menu-go"), Some('g')),
    ];
    let expected_refs: Vec<(&str, Option<char>)> = expected
        .iter()
        .map(|(label, mnemonic)| (label.as_str(), *mnemonic))
        .collect();
    assert_eq!(headers, expected_refs);

    let (_, prefs_enabled, _, prefs_accel, _) =
        find_item(&driver, &tr!("app-title"), &tr!("menu-preferences"));
    assert!(prefs_enabled);
    assert_eq!(prefs_accel.as_deref(), Some("Ctrl+,"));

    let (_, refresh_enabled, _, refresh_accel, _) =
        find_item(&driver, &tr!("menu-packages"), &tr!("action-check-updates"));
    assert!(refresh_enabled);
    assert_eq!(refresh_accel.as_deref(), Some("Ctrl+R"));

    let (_, back_enabled, _, back_accel, _) =
        find_item(&driver, &tr!("menu-go"), &tr!("menu-back"));
    assert!(!back_enabled);
    assert_eq!(back_accel.as_deref(), Some("Alt+←"));
}

#[test]
fn network_and_offline_state_drive_packages_menu_enablement() {
    let (mut driver, _dir) = driven_menu_app(FakeConfig::default());
    assert!(find_item(&driver, &tr!("menu-packages"), &tr!("action-check-updates")).1);
    assert!(find_item(&driver, &tr!("menu-packages"), &tr!("action-update-all")).1);
    assert!(
        !find_item(
            &driver,
            &tr!("menu-packages"),
            &tr!("action-restart-update")
        )
        .1
    );
    assert!(
        find_item(
            &driver,
            &tr!("menu-packages"),
            &tr!("menu-remove-unused-runtimes"),
        )
        .1
    );
    assert!(find_item(&driver, &tr!("menu-packages"), &tr!("action-add-remote")).1);

    driver.send(Message::Backend(BackendEvent::NetworkOnlineChanged(false)));
    assert!(!find_item(&driver, &tr!("menu-packages"), &tr!("action-check-updates")).1);
    assert!(!find_item(&driver, &tr!("menu-packages"), &tr!("action-update-all")).1);

    driver.send(Message::Backend(BackendEvent::NetworkOnlineChanged(true)));
    driver.send(Message::Backend(BackendEvent::UpdatesRefreshed {
        updates: Vec::new(),
        offline_state: OfflineUpdateState::Prepared { count: 2 },
        last_checked_epoch: 1_765_970_000,
    }));
    assert!(!find_item(&driver, &tr!("menu-packages"), &tr!("action-update-all")).1);
    assert!(
        find_item(
            &driver,
            &tr!("menu-packages"),
            &tr!("action-restart-update")
        )
        .1
    );

    let restart_id = find_item(
        &driver,
        &tr!("menu-packages"),
        &tr!("action-restart-update"),
    )
    .0;
    assert!(driver.activate_global_menu_item(restart_id));
    assert!(
        driver.with(|app| matches!(app.modal(), ActiveModal::ConfirmOfflineRestart { count: 2 }))
    );
}

#[test]
fn unavailable_flatpak_backend_disables_add_remote() {
    let no_flatpak = FakeConfig {
        flatpak_availability: BackendAvailability::Unavailable("Missing".to_owned()),
        ..FakeConfig::default()
    };
    let (driver, _dir) = driven_menu_app(no_flatpak);
    assert!(!find_item(&driver, &tr!("menu-packages"), &tr!("action-add-remote")).1);
}

#[test]
fn go_menu_drives_tabs_categories_and_back_navigation() {
    let (mut driver, _dir) = driven_menu_app(FakeConfig::default());
    assert_eq!(
        find_item(&driver, &tr!("menu-go"), &tr!("tab-explore")).2,
        "Radio(true)"
    );
    assert_eq!(
        find_item(&driver, &tr!("menu-go"), &tr!("tab-installed")).2,
        "Radio(false)"
    );

    let installed_id = find_item(&driver, &tr!("menu-go"), &tr!("tab-installed")).0;
    assert!(driver.activate_global_menu_item(installed_id));
    assert_eq!(driver.with(Agora::active_tab), RootTab::Installed);
    assert_eq!(
        find_item(&driver, &tr!("menu-go"), &tr!("tab-installed")).2,
        "Radio(true)"
    );

    let (_, cats_enabled, _, _, cats_kind) =
        find_item(&driver, &tr!("menu-go"), &tr!("explore-categories"));
    assert!(cats_enabled);
    assert!(cats_kind.contains(&tr!("cat-graphics")));

    driver.press("Window Menu");
    driver.press(&tr!("menu-go"));
    driver.press(&tr!("explore-categories"));
    driver.press(&tr!("cat-graphics"));
    assert!(driver.with(|app| matches!(
        app.stack.last(),
        Some(PushedPage::Category {
            category: Category::Graphics,
            ..
        })
    )));
    assert!(find_item(&driver, &tr!("menu-go"), &tr!("menu-back")).1);

    let back_id = find_item(&driver, &tr!("menu-go"), &tr!("menu-back")).0;
    assert!(driver.activate_global_menu_item(back_id));
    assert_eq!(driver.with(Agora::stack_depth), 0);
    assert!(!find_item(&driver, &tr!("menu-go"), &tr!("menu-back")).1);
}

#[test]
fn view_menu_drives_filters_search_and_system_packages() {
    let (mut driver, _dir) = driven_menu_app(FakeConfig::default());
    assert!(!find_item(&driver, &tr!("menu-view"), &tr!("menu-source-filter")).1);
    assert!(!find_item(&driver, &tr!("menu-view"), &tr!("action-clear-search")).1);

    let installed_id = find_item(&driver, &tr!("menu-go"), &tr!("tab-installed")).0;
    assert!(driver.activate_global_menu_item(installed_id));
    let (_, filter_enabled, _, _, filter_kind) =
        find_item(&driver, &tr!("menu-view"), &tr!("menu-source-filter"));
    assert!(filter_enabled);
    assert!(filter_kind.contains(&tr!("source-flatpak")));

    driver.press("Window Menu");
    driver.press(&tr!("menu-view"));
    driver.press(&tr!("menu-source-filter"));
    driver.press_as(Role::MenuItemRadio, &tr!("source-flatpak"));
    assert_eq!(
        driver.with(|app| app.installed_filter),
        SourceFilter::Flatpak
    );

    let search_id = find_item(&driver, &tr!("menu-view"), &tr!("action-search")).0;
    assert!(driver.activate_global_menu_item(search_id));
    assert_eq!(
        find_item(&driver, &tr!("menu-view"), &tr!("action-search")).2,
        "Checkbox(true)"
    );

    driver.send(Message::SearchInput("firefox".to_owned()));
    assert!(find_item(&driver, &tr!("menu-view"), &tr!("action-clear-search")).1);
    let (_, search_filter_enabled, _, _, search_filter_kind) =
        find_item(&driver, &tr!("menu-view"), &tr!("menu-source-filter"));
    assert!(search_filter_enabled);
    assert!(search_filter_kind.contains(&tr!("filter-installed")));

    let clear_id = find_item(&driver, &tr!("menu-view"), &tr!("action-clear-search")).0;
    assert!(driver.activate_global_menu_item(clear_id));
    assert!(driver.with(|app| app.search_query().is_empty()));

    let sys_pkgs_id = find_item(
        &driver,
        &tr!("menu-view"),
        &tr!("pref-show-system-packages"),
    )
    .0;
    let initial_sys = driver.with(|app| app.prefs.show_system_packages);
    assert!(driver.activate_global_menu_item(sys_pkgs_id));
    assert_eq!(
        driver.with(|app| app.prefs.show_system_packages),
        !initial_sys
    );
}

#[test]
fn app_and_packages_modals_suppress_global_menu_while_open() {
    let (mut driver, _dir) = driven_menu_app(FakeConfig::default());

    let prefs_id = find_item(&driver, &tr!("app-title"), &tr!("menu-preferences")).0;
    assert!(driver.activate_global_menu_item(prefs_id));
    assert_eq!(
        driver.with(|app| app.modal().clone()),
        ActiveModal::Preferences
    );

    let sources_id = find_item(
        &driver,
        &tr!("menu-packages"),
        &tr!("menu-software-sources"),
    )
    .0;
    assert!(!driver.activate_global_menu_item(sources_id));
    assert_eq!(
        driver.with(|app| app.modal().clone()),
        ActiveModal::Preferences
    );

    driver.send(Message::CloseModal);
    assert!(driver.activate_global_menu_item(sources_id));
    assert_eq!(driver.with(|app| app.modal().clone()), ActiveModal::Sources);
}

#[test]
fn fallback_window_menu_keeps_compact_quick_action_and_folds_top_menus() {
    let (mut driver, _dir) = driven_menu_app(FakeConfig::default());

    let before = driver.texts();
    driver.press("Window Menu");
    let after = driver.texts();
    for expected in [
        tr!("menu-software-sources"),
        tr!("menu-packages"),
        tr!("menu-view"),
        tr!("menu-go"),
        tr!("menu-preferences"),
    ] {
        let added = after
            .iter()
            .filter(|text| text.as_str() == expected.as_str())
            .count()
            - before
                .iter()
                .filter(|text| text.as_str() == expected.as_str())
                .count();
        assert_eq!(
            added, 1,
            "expected exactly one {expected:?} entry in fallback window menu"
        );
    }

    driver.press(&tr!("menu-preferences"));
    assert_eq!(
        driver.with(|app| app.modal().clone()),
        ActiveModal::Preferences
    );
    driver.send(Message::CloseModal);

    driver.set_global_menu_active(true);
    driver.press("Window Menu");
    assert!(driver.shows(&tr!("menu-software-sources")));
    assert!(!driver.shows(&tr!("menu-packages")));
    assert!(!driver.shows(&tr!("menu-preferences")));
}
