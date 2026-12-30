use std::{path::PathBuf, sync::Arc};

use agora::{
    app::{ActiveModal, Agora, Message, RootTab},
    backend::{
        BackendEvent, CatalogSnapshot,
        fake::{FakeConfig, spawn_fake_backend},
    },
    model::{
        ActiveJob, AppEntry, AppId, AppLinks, BackendAvailability, BackendError, Category,
        FlatpakScope, IconSource, JobKind, JobPhase, OfflineUpdateState, OriginInfo, OriginKey,
    },
};
use meridian_toolkit::{CheckState, settings::Settings, testing::AppDriver};

fn start_driver(config: FakeConfig) -> (AppDriver<Agora>, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temp settings dir");
    let settings = Settings::in_folder(dir.path());
    let mut driver = AppDriver::with_size(1040.0, 720.0, move |sender| {
        let backend = spawn_fake_backend(config);
        Agora::new(sender, None, backend, settings)
    });
    driver.run_until("catalog loads", |d| d.with(|app| !app.is_loading()));
    (driver, dir)
}

#[test]
fn explore_category_details_and_back_navigation() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    assert!(driver.shows("Featured"));
    assert!(driver.shows("Blender"));
    assert!(driver.shows("Graphics"));

    driver.press("Graphics");
    assert!(driver.shows("Blender"));

    driver.press("Blender");
    assert!(driver.shows("Blender Foundation"));
    assert!(driver.shows("Verified"));
    assert!(driver.shows("Home Folder Access"));
    assert!(driver.shows("Install"));

    driver.shortcut("<Alt>Left");
    assert!(!driver.shows("Blender Foundation"));
}

#[test]
fn install_and_source_switch_update_app_details() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    driver.press("Blender");
    assert!(driver.shows("Flatpak (Flathub · User)"));
    assert!(driver.shows("Home Folder Access"));

    driver.press("Install");
    driver.run_until("blender installed", |d| {
        d.with(|app| {
            app.app_by_id(&AppId("org.blender.Blender".to_owned()))
                .is_some_and(AppEntry::is_installed)
        })
    });
    assert!(driver.shows("Open"));
    assert!(driver.shows("Uninstall"));
}

#[test]
fn uninstall_simulation_warns_about_native_dependents() {
    let config = FakeConfig {
        simulate_dependents: vec!["meridian-shell".to_owned()],
        ..FakeConfig::default()
    };
    let (mut driver, _dir) = start_driver(config);

    driver.send(Message::OpenApp(AppId("org.hexmoss.Caret".to_owned())));
    assert!(driver.shows("Unsandboxed"));

    driver.press("Uninstall");
    driver.run_until("uninstall alert opens", |d| {
        d.with(|app| !matches!(app.modal(), ActiveModal::None))
    });
    assert!(driver.shows("Uninstall Caret?"));
    assert!(
        driver
            .texts()
            .iter()
            .any(|text| text.contains("meridian-shell")),
        "expected dependent package name in alert body: {:?}",
        driver.texts()
    );

    driver.press("Cancel");
    assert!(!driver.shows("Uninstall Caret?"));
}

#[test]
fn search_finds_apps_and_secondary_system_packages_and_escapes_cleanly() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    assert_eq!(driver.check_state("Search"), Some(CheckState::Unchecked));

    driver.shortcut("<Control>f");
    assert_eq!(driver.check_state("Search"), Some(CheckState::Checked));
    driver.send(Message::SearchInput("ripgrep".to_owned()));
    driver.run_until("system package results arrive", |d| {
        d.with(|app| !app.system_search_results().is_empty())
    });
    assert!(driver.shows("System Packages"));
    assert!(driver.shows("ripgrep"));

    driver.send(Message::SearchInput("nonexistent-xyz-999".to_owned()));
    driver.run_until("empty search completes", |d| {
        d.with(|app| !app.is_system_search_loading())
    });
    assert!(driver.shows("No Matching Software"));
    assert!(driver.shows("Clear Search"));

    driver.shortcut("Escape");
    assert!(driver.with(|app| app.search_query().is_empty() && app.is_search_open()));
    driver.shortcut("Escape");
    assert!(driver.with(|app| !app.is_search_open()));
    assert_eq!(driver.check_state("Search"), Some(CheckState::Unchecked));
}

#[test]
fn updates_tab_prepares_offline_updates_and_prompts_restart() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    driver.shortcut("<Control>3");
    assert!(driver.with(|app| app.active_tab() == RootTab::Updates));
    assert!(driver.shows("Firefox"));
    assert!(driver.shows("System Updates"));

    driver.press("Update All");
    driver.run_until("offline update prepared", |d| {
        d.with(|app| matches!(app.offline_state(), OfflineUpdateState::Prepared { .. }))
    });
    assert!(driver.shows("Restart and Update"));

    driver.press("Restart and Update");
    assert!(driver.shows("Restart and Install Updates?"));
    driver.press("Restart");
    driver.run_until("offline update completed", |d| {
        d.with(|app| matches!(app.offline_state(), OfflineUpdateState::CompletedSuccess))
    });
    assert!(driver.shows("System updates installed"));
}

#[test]
fn non_cancelable_job_shows_disabled_reason_and_cancelable_job_cancels() {
    let blocked = FakeConfig {
        hold_jobs_for_cancel_test: true,
        allow_cancel_held_jobs: false,
        ..FakeConfig::default()
    };
    let (mut driver, _dir) = start_driver(blocked);
    driver.press("Blender");
    driver.press("Install");
    driver.run_until("held job appears", |d| d.with(Agora::has_active_jobs));
    assert!(driver.shows("Cannot cancel during this step"));

    let cancelable = FakeConfig {
        hold_jobs_for_cancel_test: true,
        allow_cancel_held_jobs: true,
        ..FakeConfig::default()
    };
    let (mut driver2, _dir2) = start_driver(cancelable);
    driver2.press("Blender");
    driver2.press("Install");
    driver2.run_until("cancelable job appears", |d| d.with(Agora::has_active_jobs));
    driver2.press("Cancel");
    driver2.run_until("job canceled", |d| d.with(|app| !app.has_active_jobs()));
    assert!(driver2.shows("Operation canceled"));
}

#[test]
fn degrades_cleanly_to_flatpak_only_when_packagekit_is_unavailable() {
    let config = FakeConfig {
        native_availability: BackendAvailability::Unavailable(
            "PackageKit is not installed".to_owned(),
        ),
        ..FakeConfig::default()
    };
    let (mut driver, _dir) = start_driver(config);
    assert!(driver.shows(
        "System package management is unavailable on this system; showing Flatpak software only"
    ));
    assert!(driver.shows("Blender"));
    assert!(!driver.shows("Caret"));

    driver.send(Message::OpenSources);
    assert!(driver.shows("System Repositories Unavailable"));
    assert!(driver.shows("PackageKit is not installed"));
}

#[test]
fn appstream_uri_and_local_file_and_narrow_phone_layout_work() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    let bottom_switcher = |driver: &AppDriver<Agora>, min_y: f32| {
        driver.drawn_backgrounds().into_iter().find(|bg| {
            bg.rect.y > min_y
                && bg.rect.height < 64.0
                && bg.rect.width < 360.0
                && bg.radii[0] >= 12.0
        })
    };
    assert!(bottom_switcher(&driver, 500.0).is_none());
    driver.resize(390.0, 844.0);
    let bottom_bar =
        bottom_switcher(&driver, 700.0).expect("narrow view switcher should float in bottom bar");
    assert!(
        bottom_bar.rect.y > 700.0,
        "expected floating bottom switcher near bottom: {bottom_bar:?}"
    );
    driver.press("Installed");
    assert_eq!(driver.with(Agora::active_tab), RootTab::Installed);
    driver.press("Explore");
    assert_eq!(driver.with(Agora::active_tab), RootTab::Explore);

    driver.send(Message::OpenAppUri(
        "appstream://org.mozilla.firefox".to_owned(),
    ));
    assert!(driver.shows("Mozilla"));
    assert!(driver.shows("Network Access"));

    driver.send(Message::OpenLocalFile(PathBuf::from(
        "/tmp/demo.flatpakref",
    )));
    driver.run_until("local file page pushed", |d| {
        d.with(|app| app.stack_depth() == 2)
    });
    assert!(driver.shows("Flatpak Application Reference"));
    assert!(driver.shows("Install"));
}

#[test]
fn installed_tab_shows_unused_runtime_cleanup_and_preferences_persist() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    driver.shortcut("<Control>2");
    assert!(driver.shows("Firefox"));
    assert!(driver.shows("Runtimes and Add-ons"));

    driver.send(Message::RequestRemoveUnusedRuntimes);
    assert!(driver.shows("Remove 1 Unused Runtime?"));
    driver.send(Message::ConfirmRemoveUnusedRuntimes);
    driver.run_until("unused runtimes removed", |d| {
        d.with(|app| !app.has_unused_runtimes())
    });

    driver.shortcut("<Control>comma");
    assert!(driver.shows("Preferences"));
    assert!(driver.shows("Preferred Source"));
}

#[test]
fn external_link_blocks_non_http_schemes_and_updates_shows_changelog() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    driver.send(Message::OpenExternalUrl("file:///etc/passwd".to_owned()));
    assert!(driver.shows("Blocked link with unsupported scheme"));

    driver.shortcut("<Control>3");
    assert!(driver.shows("What's New"));
}

#[test]
fn degrades_cleanly_to_native_only_when_flatpak_is_unavailable() {
    let config = FakeConfig {
        flatpak_availability: BackendAvailability::Unavailable(
            "Flatpak library (libflatpak.so.0) is not installed".to_owned(),
        ),
        ..FakeConfig::default()
    };
    let (mut driver, dir) = start_driver(config.clone());
    assert!(driver.shows("Flatpak is unavailable on this system; showing system packages only"));
    assert!(driver.shows("Caret"));
    assert!(driver.shows("Blender"));
    assert!(!driver.shows("VLC"));

    driver.send(Message::OpenSources);
    assert!(driver.shows("Flatpak Unavailable"));
    assert!(driver.shows("Flatpak library (libflatpak.so.0) is not installed"));
    assert!(driver.shows("Fedora"));
    assert!(!driver.shows("Add Remote…"));
    driver.send(Message::CloseModal);

    driver.send(Message::OpenLocalFile(PathBuf::from(
        "/tmp/demo.flatpakref",
    )));
    driver.run_until("local flatpakref page pushed", |d| {
        d.with(|app| app.stack_depth() == 1)
    });
    assert!(driver.shows("Flatpak is unavailable on this system"));

    // A second launch with the same persisted settings must not repeat the notice.
    let settings = Settings::in_folder(dir.path());
    let mut second = AppDriver::with_size(1040.0, 720.0, move |sender| {
        let backend = spawn_fake_backend(config);
        Agora::new(sender, None, backend, settings)
    });
    second.run_until("second catalog loads", |d| d.with(|app| !app.is_loading()));
    assert!(!second.shows("Flatpak is unavailable on this system; showing system packages only"));
}

#[test]
fn runs_cleanly_when_neither_backend_is_available() {
    let config = FakeConfig {
        native_availability: BackendAvailability::Unavailable("No PackageKit".to_owned()),
        flatpak_availability: BackendAvailability::Unavailable("No Flatpak".to_owned()),
        ..FakeConfig::default()
    };
    let (mut driver, _dir) = start_driver(config);
    assert!(driver.shows("Neither PackageKit nor Flatpak is available on this system"));
    assert!(driver.shows("No Software Available"));

    driver.send(Message::OpenSources);
    assert!(driver.shows("Flatpak Unavailable"));
    assert!(driver.shows("System Repositories Unavailable"));
}

#[test]
fn updates_last_checked_follows_session_clock_format() {
    let config = FakeConfig {
        native_availability: BackendAvailability::Unavailable("No PackageKit".to_owned()),
        flatpak_availability: BackendAvailability::Unavailable("No Flatpak".to_owned()),
        ..FakeConfig::default()
    };
    let (mut driver, _dir) = start_driver(config);
    driver.shortcut("<Control>3");
    assert!(driver.shows("Software Is Up to Date"));

    driver.set_clock_24h(false);
    let text_12h = driver
        .texts()
        .into_iter()
        .find(|text| text.starts_with("Last checked"))
        .expect("last checked description in 12h mode");
    assert!(
        text_12h.contains("AM") || text_12h.contains("PM"),
        "expected 12h clock text, got: {text_12h}"
    );

    driver.set_clock_24h(true);
    let text_24h = driver
        .texts()
        .into_iter()
        .find(|text| text.starts_with("Last checked"))
        .expect("last checked description in 24h mode");
    assert!(
        !text_24h.contains("AM") && !text_24h.contains("PM"),
        "expected 24h clock text, got: {text_24h}"
    );
}

#[test]
fn uninstalled_flatpak_with_unknown_permissions_never_claims_sandboxed() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    let unknown_app = AppEntry {
        id: AppId("org.example.Mystery".to_owned()),
        name: "Mystery App".to_owned(),
        summary: "Uninstalled app without loaded metadata".to_owned(),
        description_markup: "<p>Test</p>".to_owned(),
        developer: Some("Example".to_owned()),
        license: None,
        age_rating: None,
        categories: vec![Category::Utilities],
        icon: IconSource::Fallback,
        screenshots: Vec::new(),
        releases: Vec::new(),
        links: AppLinks::default(),
        launchable_desktop_id: None,
        origins: vec![OriginInfo {
            key: OriginKey::Flatpak {
                scope: FlatpakScope::User,
                remote: "flathub".to_owned(),
                ref_name: "app/org.example.Mystery/x86_64/stable".to_owned(),
            },
            display_label: "Flatpak (Flathub · User)".to_owned(),
            installed: false,
            installed_version: None,
            available_version: Some("1.0".to_owned()),
            download_size: None,
            installed_size: None,
            branch: Some("stable".to_owned()),
            eol_message: None,
            verified: false,
            verified_website: None,
            permissions: None,
        }],
        featured: true,
    };
    driver.send(Message::Backend(BackendEvent::CatalogLoaded(Box::new(
        CatalogSnapshot {
            apps: vec![Arc::new(unknown_app)],
            runtimes: Vec::new(),
            updates: Vec::new(),
            repos: Vec::new(),
            native_availability: BackendAvailability::Available,
            flatpak_availability: BackendAvailability::Available,
            offline_state: OfflineUpdateState::None,
            network_online: true,
            last_checked_epoch: None,
        },
    ))));
    driver.send(Message::OpenApp(AppId("org.example.Mystery".to_owned())));
    assert!(driver.shows("Permissions Not Loaded"));
    assert!(!driver.shows("Sandboxed"));
}

#[test]
fn canceling_job_network_changes_load_error_and_remote_validation_behave_honestly() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());

    driver.send(Message::OpenApp(AppId("org.blender.Blender".to_owned())));
    driver.send(Message::Backend(BackendEvent::JobUpdated(ActiveJob {
        id: 77,
        target_key: "flatpak:user:flathub:app/org.blender.Blender/x86_64/stable".to_owned(),
        title: "Blender".to_owned(),
        kind: JobKind::Install,
        phase: JobPhase::Canceling,
        progress: Some(0.5),
        status_text: "Downloading Blender".to_owned(),
        allow_cancel: true,
    })));
    assert!(driver.shows("Canceling…"));
    assert!(!driver.shows("Cannot cancel during this step"));

    driver.shortcut("<Alt>Left");
    driver.send(Message::Backend(BackendEvent::NetworkOnlineChanged(false)));
    assert!(
        driver.shows("Offline. Connect to the internet to check for updates or install software")
    );

    driver.send(Message::Backend(BackendEvent::CatalogLoadFailed(
        BackendError::Failed("Worker failed".to_owned()),
    )));
    assert!(driver.with(|app| !app.is_loading()));
    assert!(driver.shows("Worker failed"));

    driver.send(Message::OpenAddRemote);
    driver.send(Message::AddRemoteName("bad name!".to_owned()));
    assert!(driver.shows("Remote name may contain only letters, digits, '.', '-', and '_'"));
}

#[test]
fn local_file_install_shows_inline_progress_and_uninstall_alert_names_source() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());

    driver.send(Message::OpenApp(AppId("org.hexmoss.Caret".to_owned())));
    driver.press("Uninstall");
    driver.run_until("uninstall alert opens", |d| {
        d.with(|app| !matches!(app.modal(), ActiveModal::None))
    });
    assert!(
        driver
            .texts()
            .iter()
            .any(|text| text.contains("System Package (Meridian)")),
        "expected source label in uninstall alert: {:?}",
        driver.texts()
    );
    driver.press("Cancel");

    driver.send(Message::OpenLocalFile(PathBuf::from(
        "/tmp/demo.flatpakref",
    )));
    driver.run_until("local file page opens", |d| {
        d.with(|app| app.stack_depth() == 2)
    });
    driver.send(Message::Backend(BackendEvent::JobUpdated(ActiveJob {
        id: 88,
        target_key: "local:/tmp/demo.flatpakref".to_owned(),
        title: "demo".to_owned(),
        kind: JobKind::InstallLocal,
        phase: JobPhase::Downloading,
        progress: Some(0.4),
        status_text: "Installing demo".to_owned(),
        allow_cancel: true,
    })));
    assert!(driver.shows("Installing demo"));
    assert!(driver.shows("40%"));
}

#[test]
fn phased_updates_check_and_cached_search_filter_update_cleanly() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());

    driver.send(Message::Backend(BackendEvent::UpdatesCheckStarted));
    assert!(driver.with(|app| !app.is_loading()));
    driver.shortcut("<Control>3");
    assert!(driver.shows("Checking for updates…"));
    driver.send(Message::Backend(BackendEvent::UpdatesRefreshed {
        updates: Vec::new(),
        offline_state: OfflineUpdateState::None,
        last_checked_epoch: 1_765_960_000,
    }));
    assert!(driver.shows("Software Is Up to Date"));

    driver.shortcut("<Control>f");
    driver.send(Message::SearchInput("firefox".to_owned()));
    assert!(driver.shows("Firefox"));
    driver.send(Message::SetSearchFilter(agora::model::SourceFilter::Native));
    assert!(driver.shows("Firefox"));
    driver.send(Message::SearchInput("vlc".to_owned()));
    assert!(!driver.shows("VLC"));
    driver.send(Message::SetSearchFilter(
        agora::model::SourceFilter::Flatpak,
    ));
    assert!(driver.shows("VLC"));
}

#[test]
fn canceling_job_ignores_subsequent_downloading_progress_updates() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());

    driver.send(Message::OpenApp(AppId("org.blender.Blender".to_owned())));
    let target_key = "flatpak:user:flathub:app/org.blender.Blender/x86_64/stable".to_owned();
    driver.send(Message::Backend(BackendEvent::JobUpdated(ActiveJob {
        id: 91,
        target_key: target_key.clone(),
        title: "Blender".to_owned(),
        kind: JobKind::Install,
        phase: JobPhase::Downloading,
        progress: Some(0.2),
        status_text: "Downloading: 20 MB/100 MB".to_owned(),
        allow_cancel: true,
    })));
    assert!(driver.shows("Cancel"));

    driver.press("Cancel");
    assert!(driver.shows("Canceling…"));
    assert!(!driver.shows("Cancel"));

    driver.send(Message::Backend(BackendEvent::JobUpdated(ActiveJob {
        id: 91,
        target_key,
        title: "Blender".to_owned(),
        kind: JobKind::Install,
        phase: JobPhase::Downloading,
        progress: Some(0.3),
        status_text: "Downloading: 30 MB/100 MB".to_owned(),
        allow_cancel: true,
    })));
    assert!(
        driver.shows("Canceling…"),
        "subsequent download ticks must not overwrite Canceling state"
    );
    assert!(
        !driver.shows("Cancel"),
        "Cancel button must not reappear after cancellation is requested"
    );
}

#[test]
fn catalog_snapshot_preserves_cached_screenshots_and_permissions() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    let app_id = AppId("org.blender.Blender".to_owned());
    let origin_key = OriginKey::Flatpak {
        scope: FlatpakScope::User,
        remote: "flathub".to_owned(),
        ref_name: "app/org.blender.Blender/x86_64/stable".to_owned(),
    };
    let cached_shot = PathBuf::from("/tmp/blender-shot-0.png");

    driver.send(Message::Backend(BackendEvent::MediaCached {
        app_id: app_id.clone(),
        screenshot_index: Some(0),
        full_resolution: false,
        path: cached_shot.clone(),
    }));
    driver.send(Message::Backend(BackendEvent::PermissionsLoaded {
        app_id: app_id.clone(),
        origin: origin_key.clone(),
        permissions: Some(vec![agora::model::PermissionItem {
            icon: "network-workgroup-symbolic".to_owned(),
            title: "Network access".to_owned(),
            subtitle: "Can connect to the internet".to_owned(),
            level: agora::model::PermissionLevel::Moderate,
        }]),
    }));

    let fresh_entry = driver.with(|app| {
        let mut cloned = app.app_by_id(&app_id).expect("blender").clone();
        for shot in &mut cloned.screenshots {
            shot.cached_thumbnail = None;
            shot.cached_full = None;
        }
        for origin in &mut cloned.origins {
            origin.permissions = None;
        }
        cloned
    });

    driver.send(Message::Backend(BackendEvent::CatalogLoaded(Box::new(
        CatalogSnapshot {
            apps: vec![Arc::new(fresh_entry)],
            runtimes: Vec::new(),
            updates: Vec::new(),
            repos: Vec::new(),
            native_availability: BackendAvailability::Available,
            flatpak_availability: BackendAvailability::Available,
            offline_state: OfflineUpdateState::None,
            network_online: true,
            last_checked_epoch: None,
        },
    ))));

    driver.with(|app| {
        let entry = app.app_by_id(&app_id).expect("blender after snapshot");
        assert_eq!(
            entry.screenshots[0].cached_thumbnail.as_ref(),
            Some(&cached_shot),
            "cached screenshot must survive CatalogLoaded refresh"
        );
        assert!(
            entry
                .origin(&origin_key)
                .and_then(|o| o.permissions.as_ref())
                .is_some_and(|perms| perms.len() == 1),
            "loaded permissions must survive CatalogLoaded refresh"
        );
    });
}

#[test]
fn failed_update_check_never_claims_software_is_up_to_date() {
    let config = FakeConfig {
        native_availability: BackendAvailability::Unavailable("No PackageKit".to_owned()),
        flatpak_availability: BackendAvailability::Unavailable("No Flatpak".to_owned()),
        ..FakeConfig::default()
    };
    let (mut driver, _dir) = start_driver(config);
    driver.shortcut("<Control>3");
    assert!(driver.shows("Software Is Up to Date"));

    driver.send(Message::Backend(BackendEvent::UpdatesCheckStarted));
    driver.send(Message::Backend(BackendEvent::UpdatesCheckFailed(
        BackendError::Failed("metadata download timed out".to_owned()),
    )));
    assert!(!driver.shows("Software Is Up to Date"));
    assert!(driver.shows("Could Not Check for Updates"));
    assert!(driver.shows("metadata download timed out"));
}

#[test]
fn selecting_tab_closes_active_search_and_checking_empty_updates_shows_loading() {
    let config = FakeConfig {
        native_availability: BackendAvailability::Unavailable("No PackageKit".to_owned()),
        flatpak_availability: BackendAvailability::Unavailable("No Flatpak".to_owned()),
        ..FakeConfig::default()
    };
    let (mut driver, _dir) = start_driver(config);

    driver.shortcut("<Control>f");
    driver.send(Message::SearchInput("firefox".to_owned()));
    assert!(driver.with(|app| app.is_search_open() && !app.search_query().is_empty()));

    driver.shortcut("<Control>3");
    assert!(driver.with(|app| {
        app.active_tab() == RootTab::Updates
            && !app.is_search_open()
            && app.search_query().is_empty()
    }));
    assert!(driver.shows("Software Is Up to Date"));

    driver.send(Message::Backend(BackendEvent::UpdatesCheckStarted));
    assert!(driver.shows("Checking for updates…"));
    assert!(!driver.shows("Updates Available"));
}

#[test]
fn startup_reconciles_update_timer_with_saved_preferences() {
    let dir = tempfile::tempdir().expect("temp settings dir");
    let settings = Settings::in_folder(dir.path());
    let (cmd_tx, cmd_rx) = async_channel::unbounded();
    let (_evt_tx, evt_rx) = async_channel::unbounded();
    let backend = agora::backend::BackendHandle::new(cmd_tx, evt_rx);
    let _driver = AppDriver::with_size(1040.0, 720.0, move |sender| {
        Agora::new(sender, None, backend, settings)
    });

    let mut commands = Vec::new();
    while let Ok(command) = cmd_rx.try_recv() {
        commands.push(command);
    }
    assert!(
        commands
            .iter()
            .any(|cmd| matches!(cmd, agora::backend::BackendCommand::ReconcileUpdateTimer { prefs } if prefs.auto_check_updates)),
        "expected startup ReconcileUpdateTimer command"
    );
}

#[test]
fn completed_operations_emit_desktop_notifications_and_cancels_do_not() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    assert!(driver.with(|app| app.last_desktop_notification().is_none()));

    driver.press("Blender");
    driver.press("Install");
    driver.run_until("blender installed", |d| {
        d.with(|app| {
            app.app_by_id(&AppId("org.blender.Blender".to_owned()))
                .is_some_and(AppEntry::is_installed)
        })
    });
    driver.with(|app| {
        let note = app
            .last_desktop_notification()
            .expect("install notification");
        assert_eq!(note.title, "Installation Complete");
        assert_eq!(note.body, "Blender installed");
        assert_eq!(note.icon.as_deref(), Some(agora::model::APP_ID));
    });

    driver.send(Message::OpenApp(AppId("org.hexmoss.Caret".to_owned())));
    driver.press("Uninstall");
    driver.run_until("uninstall alert opens", |d| {
        d.with(|app| !matches!(app.modal(), ActiveModal::None))
    });
    driver.press("Uninstall");
    driver.run_until("caret uninstalled", |d| {
        d.with(|app| {
            app.app_by_id(&AppId("org.hexmoss.Caret".to_owned()))
                .is_some_and(|entry| !entry.is_installed())
        })
    });
    driver.with(|app| {
        let note = app
            .last_desktop_notification()
            .expect("uninstall notification");
        assert_eq!(note.title, "Uninstall Complete");
        assert_eq!(note.body, "Caret uninstalled");
        assert_eq!(note.icon.as_deref(), Some(agora::model::APP_ID));
    });

    driver.shortcut("<Control>3");
    driver.press("Update All");
    driver.run_until("offline update prepared", |d| {
        d.with(|app| matches!(app.offline_state(), OfflineUpdateState::Prepared { .. }))
    });
    driver.with(|app| {
        let note = app
            .last_desktop_notification()
            .expect("offline prepared notification");
        assert_eq!(note.id, "offline-updates-ready");
        assert_eq!(note.title, "Restart to Install Updates");
        assert_eq!(note.icon.as_deref(), Some(agora::model::APP_ID));
        assert_eq!(note.default_action.as_deref(), Some("show-updates"));
        assert_eq!(note.buttons.len(), 1);
        assert_eq!(note.buttons[0].action, "show-updates");
    });

    let (mut live_driver, _live_dir) = start_driver(FakeConfig::default());
    live_driver.send(Message::SetNativeOfflineUpdates(false));
    live_driver.shortcut("<Control>3");
    live_driver.press("Update All");
    live_driver.run_until("live updates finished", |d| {
        d.with(|app| app.last_desktop_notification().is_some())
    });
    live_driver.with(|app| {
        let note = app
            .last_desktop_notification()
            .expect("update all notification");
        assert_eq!(note.id, "updates-complete");
        assert_eq!(note.title, "Software Updated");
        assert_eq!(note.icon.as_deref(), Some(agora::model::APP_ID));
        assert_eq!(note.default_action.as_deref(), Some("show-updates"));
    });

    let cancelable = FakeConfig {
        hold_jobs_for_cancel_test: true,
        allow_cancel_held_jobs: true,
        ..FakeConfig::default()
    };
    let (mut cancel_driver, _cancel_dir) = start_driver(cancelable);
    cancel_driver.press("Blender");
    cancel_driver.press("Install");
    cancel_driver.run_until("held job appears", |d| d.with(Agora::has_active_jobs));
    cancel_driver.press("Cancel");
    cancel_driver.run_until("job canceled", |d| d.with(|app| !app.has_active_jobs()));
    assert!(cancel_driver.with(|app| app.last_desktop_notification().is_none()));
}

#[test]
fn notification_action_raises_window_and_opens_updates_tab() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    driver.shortcut("<Control>f");
    assert!(driver.with(Agora::is_search_open));

    driver.send(Message::NotificationAction(
        meridian_toolkit::notifications::NotificationAction::new(
            "updates-available",
            "show-updates",
        ),
    ));
    assert_eq!(driver.raised_count(), 1);
    assert_eq!(driver.with(Agora::active_tab), RootTab::Updates);
    assert!(driver.with(|app| !app.is_search_open()));

    let pre_prepared = FakeConfig {
        offline_state: OfflineUpdateState::Prepared { count: 2 },
        ..FakeConfig::default()
    };
    let (pre_driver, _pre_dir) = start_driver(pre_prepared);
    assert!(pre_driver.with(|app| app.last_desktop_notification().is_none()));

    driver.send(Message::Backend(BackendEvent::UpdatesRefreshed {
        updates: Vec::new(),
        offline_state: OfflineUpdateState::Prepared { count: 3 },
        last_checked_epoch: 1_765_970_000,
    }));
    driver.with(|app| {
        let note = app
            .last_desktop_notification()
            .expect("offline state transition notification");
        assert_eq!(note.id, "offline-updates-ready");
        assert_eq!(
            note.body,
            "3 system updates are ready to install on restart"
        );
    });
}

#[test]
fn narrow_root_view_uses_toolkit_bottom_clearance_with_bottom_switcher() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    let bottom_switcher = |driver: &AppDriver<Agora>| {
        driver.drawn_backgrounds().into_iter().find(|bg| {
            bg.rect.y > 500.0
                && bg.rect.height < 64.0
                && bg.rect.width < 360.0
                && bg.radii[0] >= 12.0
        })
    };
    driver.resize(420.0, 640.0);
    assert!(
        bottom_switcher(&driver).is_some(),
        "narrow root page must mount the floating bottom switcher"
    );
    assert!(driver.shows("Blender"));
    driver.resize(1000.0, 720.0);
    assert!(
        bottom_switcher(&driver).is_none(),
        "wide root page must return the switcher to the top toolbar"
    );
}

#[test]
fn remove_unused_runtimes_requires_confirmation_and_escape_cancels() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    driver.shortcut("<Control>2");
    assert!(driver.with(Agora::has_unused_runtimes));

    driver.press("Runtimes and Add-ons");
    assert!(driver.shows("Remove Unused"));

    driver.press("Remove Unused");
    assert!(
        driver.with(|app| !matches!(app.modal(), ActiveModal::None)),
        "expected confirmation modal before removing unused runtimes"
    );
    assert!(driver.shows("Remove 1 Unused Runtime?"));
    let expected_size = agora::format::format_bytes(510_000_000);
    assert!(
        driver
            .texts()
            .iter()
            .any(|text| text.contains(&expected_size)),
        "expected reclaimable size {expected_size} in alert body: {:?}",
        driver.texts()
    );
    assert!(driver.shows("Cancel"));
    assert!(driver.shows("Remove"));
    assert!(
        driver.with(Agora::has_unused_runtimes),
        "unused runtimes must remain until confirmed"
    );

    driver.shortcut("Escape");
    assert!(driver.with(|app| matches!(app.modal(), ActiveModal::None)));
    assert!(driver.with(Agora::has_unused_runtimes));

    driver.press("Remove Unused");
    assert!(driver.shows("Remove 1 Unused Runtime?"));
    driver.press("Cancel");
    assert!(driver.with(|app| matches!(app.modal(), ActiveModal::None)));
    assert!(driver.with(Agora::has_unused_runtimes));

    driver.press("Remove Unused");
    assert!(driver.shows("Remove 1 Unused Runtime?"));
    driver.press("Remove");
    driver.run_until("unused runtimes removed", |d| {
        d.with(|app| !app.has_unused_runtimes())
    });
    assert!(driver.with(|app| matches!(app.modal(), ActiveModal::None)));
}

#[test]
fn filtered_category_apps_reuses_cached_arc_without_reallocating() {
    let (driver, _dir) = start_driver(FakeConfig::default());
    driver.with(|app| {
        let category = app
            .categories_with_apps()
            .first()
            .expect("at least one populated category")
            .0;
        for filter in [
            agora::model::SourceFilter::All,
            agora::model::SourceFilter::Flatpak,
            agora::model::SourceFilter::Native,
        ] {
            let first = app.apps_in_category(category, filter);
            let second = app.apps_in_category(category, filter);
            assert!(
                std::sync::Arc::ptr_eq(&first, &second),
                "apps_in_category({category:?}, {filter:?}) must return a cached Arc slice"
            );
        }
    });
}

#[test]
fn disabling_system_packages_or_filtering_to_flatpak_clears_search_spinner() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());

    driver.shortcut("<Control>f");
    driver.send(Message::SearchInput("zzzz-no-match-query".to_owned()));
    assert!(driver.with(Agora::is_system_search_loading));
    assert!(driver.shows("Searching system packages…"));

    // Filtering to Flatpak hides the system search spinner and shows empty state.
    driver.send(Message::SetSearchFilter(
        agora::model::SourceFilter::Flatpak,
    ));
    assert!(
        !driver.shows("Searching system packages…"),
        "Flatpak filter must hide system package loading spinner"
    );
    assert!(
        driver.shows("No Matching Software"),
        "Flatpak filter with no hits must show empty search state: {:?}",
        driver.texts()
    );

    // Switching back to All and disabling show_system_packages clears system_search_loading.
    driver.send(Message::SetSearchFilter(agora::model::SourceFilter::All));
    assert!(driver.with(Agora::is_system_search_loading));
    driver.send(Message::SetShowSystemPackages(false));
    assert!(
        !driver.with(Agora::is_system_search_loading),
        "disabling show_system_packages must clear system_search_loading"
    );
    assert!(!driver.shows("Searching system packages…"));
    assert!(driver.shows("No Matching Software"));
}

#[test]
fn caching_app_icon_patches_only_affected_category_slices() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    let app_id = AppId("org.blender.Blender".to_owned());
    let (touched_cat, untouched_cat) = driver.with(|app| {
        let blender = app.app_by_id(&app_id).expect("blender present");
        let touched = blender.categories[0];
        let untouched = agora::model::Category::ALL
            .into_iter()
            .find(|cat| {
                !blender.categories.contains(cat)
                    && !app
                        .apps_in_category(*cat, agora::model::SourceFilter::All)
                        .is_empty()
            })
            .expect("an unrelated populated category exists");
        (touched, untouched)
    });

    let before_untouched =
        driver.with(|app| app.apps_in_category(untouched_cat, agora::model::SourceFilter::All));
    let before_touched =
        driver.with(|app| app.apps_in_category(touched_cat, agora::model::SourceFilter::All));
    let icon_path = PathBuf::from("/tmp/blender-cached-icon.png");

    driver.send(Message::Backend(BackendEvent::MediaCached {
        app_id: app_id.clone(),
        screenshot_index: None,
        full_resolution: false,
        path: icon_path.clone(),
    }));

    driver.with(|app| {
        let after_untouched = app.apps_in_category(untouched_cat, agora::model::SourceFilter::All);
        let after_touched = app.apps_in_category(touched_cat, agora::model::SourceFilter::All);
        assert!(
            Arc::ptr_eq(&before_untouched, &after_untouched),
            "caching an icon must not rebuild unrelated category slices"
        );
        assert!(
            !Arc::ptr_eq(&before_touched, &after_touched),
            "caching an icon must patch the affected category slice"
        );
        let updated = after_touched
            .iter()
            .find(|entry| entry.id == app_id)
            .expect("blender still in category");
        assert_eq!(updated.icon, agora::model::IconSource::LocalFile(icon_path));
    });
}
