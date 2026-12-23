use std::{fs, path::PathBuf};

use futures_util::StreamExt;
use meridian_loop::bus::{self, Properties};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use crate::{model::BackendError, settings::AgoraPreferences};

const LOGIND_SERVICE: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_IFACE: &str = "org.freedesktop.login1.Manager";

const NM_SERVICE: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const NM_IFACE: &str = "org.freedesktop.NetworkManager";
// NM_STATE_CONNECTED_SITE (60) and NM_STATE_CONNECTED_GLOBAL (70) indicate routable connectivity;
// NM_STATE_CONNECTED_LOCAL (50) is link-local only and cannot reach package repositories.
const NM_STATE_CONNECTED_SITE: u32 = 60;

const SYSTEMD_SERVICE: &str = "org.freedesktop.systemd1";
const SYSTEMD_PATH: &str = "/org/freedesktop/systemd1";
const SYSTEMD_IFACE: &str = "org.freedesktop.systemd1.Manager";
const SYSTEMD_UNIT_IFACE: &str = "org.freedesktop.systemd1.Unit";
const UPDATE_TIMER_UNIT: &str = "agora-updates.timer";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerReconcileAction {
    None,
    EnableAndStart { write_override: bool },
    Start { write_override: bool },
    SyncOverride,
    DisableAndStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkStatus {
    pub online: bool,
    pub metered: bool,
}

impl Default for NetworkStatus {
    fn default() -> Self {
        Self {
            online: true,
            metered: false,
        }
    }
}

pub async fn query_network_status() -> NetworkStatus {
    let Ok(conn) = bus::system().await else {
        return NetworkStatus::default();
    };
    let metered = read_u32_prop(&conn, (NM_SERVICE, NM_PATH, NM_IFACE), "Metered")
        .await
        .is_some_and(|value| matches!(value, 1 | 3));
    let state = read_u32_prop(&conn, (NM_SERVICE, NM_PATH, NM_IFACE), "State").await;
    let online = state.is_none_or(is_nm_state_online);
    NetworkStatus { online, metered }
}

pub const fn is_nm_state_online(state: u32) -> bool {
    state >= NM_STATE_CONNECTED_SITE
}

pub async fn watch_network_online(mut on_change: impl FnMut(bool)) {
    let Ok(conn) = bus::system().await else {
        return;
    };
    let Ok(signals) = bus::signals(
        &conn,
        (Some(NM_SERVICE), NM_PATH, bus::PROPERTIES),
        Some("PropertiesChanged"),
    )
    .await
    else {
        return;
    };
    let mut signals = std::pin::pin!(signals);
    while let Some(msg) = signals.next().await {
        let Some((iface, changed, _)) = bus::body::<(String, Properties, Vec<String>)>(&msg) else {
            continue;
        };
        if iface != NM_IFACE {
            continue;
        }
        if let Some(state) = changed.get("State").and_then(|v| u32::try_from(v).ok()) {
            on_change(is_nm_state_online(state));
        }
    }
}

pub async fn request_reboot() -> Result<(), BackendError> {
    let conn = bus::system()
        .await
        .map_err(|err| BackendError::Unavailable(err.to_string()))?;
    bus::ask_authorized::<()>(
        &conn,
        (LOGIND_SERVICE, LOGIND_PATH, LOGIND_IFACE),
        "Reboot",
        &(true,),
    )
    .await
    .map_err(|err| BackendError::Failed(format!("Could not restart system: {err}")))
}

pub async fn sync_update_timer(prefs: &AgoraPreferences) {
    let (dir, dropin) = timer_override_paths();
    if !write_override_off_thread(&dir, &dropin, prefs).await {
        return;
    }

    let Ok(session) = bus::session().await else {
        return;
    };
    reload_systemd(&session).await;
    set_timer_enabled(&session, prefs.auto_check_updates).await;
    set_timer_active(&session, prefs.auto_check_updates).await;
}

pub async fn reconcile_update_timer(prefs: &AgoraPreferences) {
    let Ok(session) = bus::session().await else {
        return;
    };
    let Some(unit_file_state) = query_timer_file_state(&session).await else {
        return;
    };
    let active_state = query_timer_active_state(&session).await;
    let (dir, dropin) = timer_override_paths();
    let dropin_read = dropin.clone();
    let existing_override =
        meridian_loop::off_thread(move || fs::read_to_string(&dropin_read).ok())
            .await
            .ok()
            .flatten();

    match plan_startup_timer_reconcile(
        prefs,
        &unit_file_state,
        &active_state,
        existing_override.as_deref(),
    ) {
        TimerReconcileAction::None => {}
        TimerReconcileAction::EnableAndStart { write_override } => {
            if write_override && !write_override_off_thread(&dir, &dropin, prefs).await {
                return;
            }
            reload_systemd(&session).await;
            set_timer_enabled(&session, true).await;
            set_timer_active(&session, true).await;
        }
        TimerReconcileAction::Start { write_override } => {
            if write_override && !write_override_off_thread(&dir, &dropin, prefs).await {
                return;
            }
            reload_systemd(&session).await;
            set_timer_active(&session, true).await;
        }
        TimerReconcileAction::SyncOverride => {
            if write_override_off_thread(&dir, &dropin, prefs).await {
                reload_systemd(&session).await;
            }
        }
        TimerReconcileAction::DisableAndStop => {
            set_timer_enabled(&session, false).await;
            set_timer_active(&session, false).await;
        }
    }
}

pub fn plan_startup_timer_reconcile(
    prefs: &AgoraPreferences,
    unit_file_state: &str,
    active_state: &str,
    existing_override: Option<&str>,
) -> TimerReconcileAction {
    if matches!(unit_file_state, "masked" | "masked-runtime") {
        return TimerReconcileAction::None;
    }
    let is_enabled = matches!(unit_file_state, "enabled" | "enabled-runtime");
    let is_active = matches!(active_state, "active" | "activating" | "reloading");
    if !prefs.auto_check_updates {
        return if is_enabled || is_active {
            TimerReconcileAction::DisableAndStop
        } else {
            TimerReconcileAction::None
        };
    }

    let desired_override = render_timer_override(prefs);
    let override_matches = existing_override == Some(desired_override.as_str());
    if unit_file_state == "disabled" {
        if existing_override.is_some() {
            // Preserve an explicit `systemctl --user disable` once Agora has synced the drop-in.
            return TimerReconcileAction::None;
        }
        return TimerReconcileAction::EnableAndStart {
            write_override: true,
        };
    }
    if is_enabled || matches!(unit_file_state, "static" | "indirect") {
        if !is_active {
            return TimerReconcileAction::Start {
                write_override: !override_matches,
            };
        }
        if !override_matches {
            return TimerReconcileAction::SyncOverride;
        }
    }
    TimerReconcileAction::None
}

fn timer_override_paths() -> (PathBuf, PathBuf) {
    let dir = meridian_dirs::config_home()
        .join("systemd")
        .join("user")
        .join("agora-updates.timer.d");
    let dropin = dir.join("override.conf");
    (dir, dropin)
}

async fn write_override_off_thread(
    dir: &std::path::Path,
    dropin: &std::path::Path,
    prefs: &AgoraPreferences,
) -> bool {
    let dir = dir.to_path_buf();
    let dropin = dropin.to_path_buf();
    let prefs_owned = prefs.clone();
    let written =
        meridian_loop::off_thread(move || write_timer_override(&dir, &dropin, &prefs_owned)).await;
    if !matches!(written, Ok(Ok(()))) {
        tracing::warn!("could not write update timer override");
        return false;
    }
    true
}

async fn query_timer_file_state(session: &zbus::Connection) -> Option<String> {
    let reply = session
        .call_method(
            Some(SYSTEMD_SERVICE),
            SYSTEMD_PATH,
            Some(SYSTEMD_IFACE),
            "GetUnitFileState",
            &(UPDATE_TIMER_UNIT,),
        )
        .await
        .ok()?;
    reply.body().deserialize::<(String,)>().ok().map(|(s,)| s)
}

async fn query_timer_active_state(session: &zbus::Connection) -> String {
    let Ok(reply) = session
        .call_method(
            Some(SYSTEMD_SERVICE),
            SYSTEMD_PATH,
            Some(SYSTEMD_IFACE),
            "GetUnit",
            &(UPDATE_TIMER_UNIT,),
        )
        .await
    else {
        return "inactive".to_owned();
    };
    let Ok((unit_path,)) = reply.body().deserialize::<(OwnedObjectPath,)>() else {
        return "inactive".to_owned();
    };
    read_string_prop(
        session,
        (SYSTEMD_SERVICE, unit_path.as_str(), SYSTEMD_UNIT_IFACE),
        "ActiveState",
    )
    .await
    .unwrap_or_else(|| "inactive".to_owned())
}

async fn reload_systemd(session: &zbus::Connection) {
    if let Err(error) = session
        .call_method(
            Some(SYSTEMD_SERVICE),
            SYSTEMD_PATH,
            Some(SYSTEMD_IFACE),
            "Reload",
            &(),
        )
        .await
    {
        tracing::warn!("could not reload user systemd daemon: {error}");
    }
}

async fn set_timer_enabled(session: &zbus::Connection, enabled: bool) {
    let units = [UPDATE_TIMER_UNIT];
    let result = if enabled {
        session
            .call_method(
                Some(SYSTEMD_SERVICE),
                SYSTEMD_PATH,
                Some(SYSTEMD_IFACE),
                "EnableUnitFiles",
                &(units.as_slice(), false, false),
            )
            .await
    } else {
        session
            .call_method(
                Some(SYSTEMD_SERVICE),
                SYSTEMD_PATH,
                Some(SYSTEMD_IFACE),
                "DisableUnitFiles",
                &(units.as_slice(), false),
            )
            .await
    };
    if let Err(error) = result {
        tracing::warn!("could not persist {UPDATE_TIMER_UNIT} enablement: {error}");
    }
}

async fn set_timer_active(session: &zbus::Connection, active: bool) {
    let action = if active { "StartUnit" } else { "StopUnit" };
    if let Err(error) = session
        .call_method(
            Some(SYSTEMD_SERVICE),
            SYSTEMD_PATH,
            Some(SYSTEMD_IFACE),
            action,
            &(UPDATE_TIMER_UNIT, "replace"),
        )
        .await
    {
        tracing::warn!("could not {action} {UPDATE_TIMER_UNIT}: {error}");
    }
}

pub fn render_timer_override(prefs: &AgoraPreferences) -> String {
    let duration = prefs.check_interval.systemd_duration();
    format!("[Timer]\nOnUnitActiveSec=\nOnUnitActiveSec={duration}\n")
}

pub fn write_timer_override(
    dir: &std::path::Path,
    dropin: &std::path::Path,
    prefs: &AgoraPreferences,
) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let content = render_timer_override(prefs);
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    std::io::Write::write_all(&mut tmp, content.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(dropin).map_err(|err| err.error)?;
    Ok(())
}

async fn read_u32_prop(
    conn: &zbus::Connection,
    (service, path, iface): (&str, &str, &str),
    name: &str,
) -> Option<u32> {
    let reply = conn
        .call_method(
            Some(service),
            path,
            Some(bus::PROPERTIES),
            "Get",
            &(iface, name),
        )
        .await
        .ok()?;
    let (val,): (OwnedValue,) = reply.body().deserialize().ok()?;
    u32::try_from(&val).ok()
}

async fn read_string_prop(
    conn: &zbus::Connection,
    (service, path, iface): (&str, &str, &str),
    name: &str,
) -> Option<String> {
    let reply = conn
        .call_method(
            Some(service),
            path,
            Some(bus::PROPERTIES),
            "Get",
            &(iface, name),
        )
        .await
        .ok()?;
    let (val,): (OwnedValue,) = reply.body().deserialize().ok()?;
    String::try_from(val).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::CheckInterval;

    #[test]
    fn writes_systemd_timer_dropin_for_interval() {
        let dir = tempfile::tempdir().expect("tempdir");
        let dropin = dir.path().join("override.conf");
        let prefs = AgoraPreferences {
            check_interval: CheckInterval::SixHours,
            ..AgoraPreferences::default()
        };
        write_timer_override(dir.path(), &dropin, &prefs).expect("write timer override");
        let written = fs::read_to_string(&dropin).expect("read override");
        assert!(written.contains("OnUnitActiveSec=6h"));
        assert!(!is_nm_state_online(50));
        assert!(is_nm_state_online(60));
        assert!(is_nm_state_online(70));
    }

    #[test]
    fn startup_timer_reconcile_enables_fresh_install_and_respects_manual_disable_or_mask() {
        let default_prefs = AgoraPreferences::default();
        let default_override = render_timer_override(&default_prefs);

        assert_eq!(
            plan_startup_timer_reconcile(&default_prefs, "disabled", "inactive", None),
            TimerReconcileAction::EnableAndStart {
                write_override: true
            }
        );
        assert_eq!(
            plan_startup_timer_reconcile(
                &default_prefs,
                "disabled",
                "inactive",
                Some(&default_override),
            ),
            TimerReconcileAction::None
        );
        assert_eq!(
            plan_startup_timer_reconcile(&default_prefs, "masked", "inactive", None),
            TimerReconcileAction::None
        );
        assert_eq!(
            plan_startup_timer_reconcile(&default_prefs, "masked-runtime", "inactive", None),
            TimerReconcileAction::None
        );
        assert_eq!(
            plan_startup_timer_reconcile(&default_prefs, "enabled", "inactive", None),
            TimerReconcileAction::Start {
                write_override: true
            }
        );
        assert_eq!(
            plan_startup_timer_reconcile(
                &default_prefs,
                "enabled",
                "active",
                Some(&default_override),
            ),
            TimerReconcileAction::None
        );
        let weekly = AgoraPreferences {
            check_interval: CheckInterval::Weekly,
            ..AgoraPreferences::default()
        };
        assert_eq!(
            plan_startup_timer_reconcile(&weekly, "enabled", "active", Some(&default_override)),
            TimerReconcileAction::SyncOverride
        );
        let disabled_prefs = AgoraPreferences {
            auto_check_updates: false,
            ..AgoraPreferences::default()
        };
        assert_eq!(
            plan_startup_timer_reconcile(
                &disabled_prefs,
                "enabled",
                "active",
                Some(&default_override),
            ),
            TimerReconcileAction::DisableAndStop
        );
        assert_eq!(
            plan_startup_timer_reconcile(
                &disabled_prefs,
                "disabled",
                "inactive",
                Some(&default_override),
            ),
            TimerReconcileAction::None
        );
    }
}
