use std::{fs, path::PathBuf};

use meridian_loop::bus;
use zbus::zvariant::OwnedValue;

use crate::{model::BackendError, settings::AgoraPreferences};

const LOGIND_SERVICE: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_IFACE: &str = "org.freedesktop.login1.Manager";

const NM_SERVICE: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const NM_IFACE: &str = "org.freedesktop.NetworkManager";

const SYSTEMD_SERVICE: &str = "org.freedesktop.systemd1";
const SYSTEMD_PATH: &str = "/org/freedesktop/systemd1";
const SYSTEMD_IFACE: &str = "org.freedesktop.systemd1.Manager";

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
    // NetworkManager states >= 50 mean local/site/global connected; 70 is full global connectivity.
    let online = state.is_none_or(|value| value >= 60);
    NetworkStatus { online, metered }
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
    let dir: PathBuf = meridian_dirs::config_home()
        .join("systemd")
        .join("user")
        .join("agora-updates.timer.d");
    let dropin = dir.join("override.conf");
    let prefs_owned = prefs.clone();

    let written =
        meridian_loop::off_thread(move || write_timer_override(&dir, &dropin, &prefs_owned)).await;
    if !matches!(written, Ok(Ok(()))) {
        tracing::warn!("could not write update timer override");
        return;
    }

    let Ok(session) = bus::session().await else {
        return;
    };
    let _ = session
        .call_method(
            Some(SYSTEMD_SERVICE),
            SYSTEMD_PATH,
            Some(SYSTEMD_IFACE),
            "Reload",
            &(),
        )
        .await;
    let action = if prefs.auto_check_updates {
        "StartUnit"
    } else {
        "StopUnit"
    };
    let _ = session
        .call_method(
            Some(SYSTEMD_SERVICE),
            SYSTEMD_PATH,
            Some(SYSTEMD_IFACE),
            action,
            &("agora-updates.timer", "replace"),
        )
        .await;
}

pub fn write_timer_override(
    dir: &std::path::Path,
    dropin: &std::path::Path,
    prefs: &AgoraPreferences,
) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let duration = prefs.check_interval.systemd_duration();
    let content = format!("[Timer]\nOnUnitActiveSec=\nOnUnitActiveSec={duration}\n");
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::CheckInterval;

    #[test]
    fn writes_systemd_timer_dropin_for_interval() {
        let dir = tempfile::tempdir().unwrap();
        let dropin = dir.path().join("override.conf");
        let prefs = AgoraPreferences {
            check_interval: CheckInterval::SixHours,
            ..AgoraPreferences::default()
        };
        write_timer_override(dir.path(), &dropin, &prefs).unwrap();
        let written = fs::read_to_string(&dropin).unwrap();
        assert!(written.contains("OnUnitActiveSec=6h"));
    }
}
