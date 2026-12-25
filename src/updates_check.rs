use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
};

use meridian_toolkit::{
    notifications::{Notification, Notifier, Priority},
    settings::Settings,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    backend::{flatpak, packagekit::PackageKitClient, power},
    model::{APP_ID, PendingUpdate},
    settings::AgoraPreferences,
    state_file, tr,
};

#[derive(Debug, Error)]
enum UpdateCheckError {
    #[error("update check failed: {0}")]
    Check(String),
    #[error("notification failed: {0}")]
    Notify(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotificationStep {
    ClearState,
    Skip,
    Send,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct LastNotified {
    items: Vec<String>,
}

pub fn run_check_updates() -> ExitCode {
    run_with_check(check_and_notify())
}

fn run_with_check<F>(task: F) -> ExitCode
where
    F: std::future::Future<Output = Result<(), UpdateCheckError>> + 'static,
{
    let Ok(mut looping) = meridian_loop::Loop::new() else {
        tracing::error!("cannot initialize loop for update check");
        return ExitCode::FAILURE;
    };

    let succeeded = std::rc::Rc::new(std::cell::Cell::new(false));
    let recorded = std::rc::Rc::clone(&succeeded);
    meridian_loop::spawn(async move {
        match task.await {
            Ok(()) => recorded.set(true),
            Err(error) => tracing::warn!("background update check failed: {error}"),
        }
        meridian_loop::quit();
    });

    if let Err(error) = looping.run() {
        tracing::error!("update check loop failed: {error}");
        return ExitCode::FAILURE;
    }
    if succeeded.get() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn decide_notification_step(
    previous: &[String],
    current: &[String],
    had_check_error: bool,
) -> NotificationStep {
    if current.is_empty() {
        if had_check_error {
            NotificationStep::Skip
        } else {
            NotificationStep::ClearState
        }
    } else if should_notify(previous, current) {
        NotificationStep::Send
    } else {
        NotificationStep::Skip
    }
}

async fn check_and_notify() -> Result<(), UpdateCheckError> {
    let settings = Settings::of(APP_ID);
    let prefs: AgoraPreferences = settings.get();
    if !prefs.auto_check_updates {
        return Ok(());
    }

    let network = power::query_network_status().await;
    if !network.online || (prefs.skip_metered_connections && network.metered) {
        return Ok(());
    }

    let (updates, check_errors) = collect_available_updates().await;

    let state_path = last_notified_path();
    let previous = read_last_notified(&state_path);
    let current = fingerprint_updates(&updates);

    match decide_notification_step(&previous.items, &current, !check_errors.is_empty()) {
        NotificationStep::ClearState => {
            if let Err(error) = write_last_notified(&state_path, &LastNotified::default()) {
                tracing::warn!("could not clear last-notified update state: {error}");
            }
            return Ok(());
        }
        NotificationStep::Skip => {}
        NotificationStep::Send => {
            let notifier = Notifier::new(APP_ID, tr!("app-title"));
            let note = build_updates_notification(&updates);
            notifier
                .send(&note)
                .await
                .map_err(|err| UpdateCheckError::Notify(err.to_string()))?;

            if let Err(error) = write_last_notified(&state_path, &LastNotified { items: current }) {
                tracing::warn!("could not persist last-notified update state: {error}");
            }
        }
    }

    if !check_errors.is_empty() {
        return Err(UpdateCheckError::Check(check_errors.join("; ")));
    }
    Ok(())
}

fn build_updates_notification(updates: &[PendingUpdate]) -> Notification {
    let security_count = updates.iter().filter(|item| item.is_security()).count();
    let body = if security_count > 0 {
        tr!(
            "notification-updates-security-body",
            count = updates.len() as u64,
            security = security_count as u64
        )
    } else {
        tr!("notification-updates-body", count = updates.len() as u64)
    };

    Notification::new("updates-available", tr!("notification-updates-title"))
        .body(body)
        .icon(APP_ID)
        .priority(if security_count > 0 {
            Priority::High
        } else {
            Priority::Normal
        })
        .default_action("show-updates")
        .button(tr!("action-open-updates"), "show-updates")
}

async fn collect_available_updates() -> (Vec<PendingUpdate>, Vec<String>) {
    let mut updates = Vec::new();
    let mut errors = Vec::new();

    if flatpak::is_available() {
        if let Ok((fp_updates, fp_error)) =
            meridian_loop::off_thread(|| flatpak::list_updates(true)).await
        {
            updates.extend(fp_updates);
            if let Some(error) = fp_error {
                tracing::warn!("background Flatpak update query failed: {error}");
                errors.push(error.to_string());
            }
        } else {
            tracing::warn!("background Flatpak update worker panicked");
            errors.push("Flatpak update worker panicked".to_owned());
        }
    }

    if let Ok(pk) = PackageKitClient::connect().await {
        if let Err(error) = pk.refresh_cache(false, true).await {
            tracing::debug!("background PackageKit cache refresh failed: {error}");
        }
        match pk.list_updates(true).await {
            Ok(native_updates) => updates.extend(native_updates),
            Err(error) => {
                tracing::warn!("background PackageKit update query failed: {error}");
                errors.push(error.to_string());
            }
        }
    }

    (updates, errors)
}

pub fn fingerprint_updates(updates: &[PendingUpdate]) -> Vec<String> {
    let mut keys: Vec<String> = updates
        .iter()
        .map(|item| {
            let revision = item
                .latest_commit
                .as_deref()
                .filter(|commit| !commit.is_empty())
                .unwrap_or(&item.new_version);
            format!("{}={revision}", item.origin.stable_id())
        })
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

pub fn should_notify(previous: &[String], current: &[String]) -> bool {
    !current.is_empty() && previous != current
}

fn last_notified_path() -> PathBuf {
    meridian_dirs::state_home()
        .join("agora")
        .join("last-notified.toml")
}

fn read_last_notified(path: &Path) -> LastNotified {
    state_file::read_optional_text(path)
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_last_notified(path: &Path, state: &LastNotified) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let encoded = toml::to_string(state).map_err(std::io::Error::other)?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(encoded.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|err| err.error)?;
    Ok(())
}

#[cfg(test)]
mod tests;
