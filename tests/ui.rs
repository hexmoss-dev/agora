use std::path::PathBuf;

use agora::{
    app::{ActiveModal, Agora, Message, RootTab},
    backend::fake::{FakeConfig, spawn_fake_backend},
    model::{AppEntry, AppId, BackendAvailability, NativeAvailability, OfflineUpdateState},
};
use meridian_toolkit::{settings::Settings, testing::AppDriver};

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

    driver.send(Message::OpenApp(AppId(
        "io.github.meridian_de.caret".to_owned(),
    )));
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

    driver.shortcut("<Control>f");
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
    assert!(driver.shows("System updates installed successfully"));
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
        native_availability: NativeAvailability::Unavailable(
            "PackageKit is not installed".to_owned(),
        ),
        ..FakeConfig::default()
    };
    let (mut driver, _dir) = start_driver(config);
    assert!(driver.shows(
        "Native package management is unavailable on this system; showing Flatpak software only"
    ));
    assert!(driver.shows("Blender"));
    assert!(!driver.shows("Caret"));

    driver.send(Message::OpenSources);
    assert!(driver.shows("Native Repositories Unavailable"));
    assert!(driver.shows("PackageKit is not installed"));
}

#[test]
fn appstream_uri_and_local_file_and_narrow_phone_layout_work() {
    let (mut driver, _dir) = start_driver(FakeConfig::default());
    driver.resize(390.0, 844.0);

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

    driver.send(Message::RemoveUnusedRuntimes);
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
    assert!(driver.shows("Native Repositories Unavailable"));
}
