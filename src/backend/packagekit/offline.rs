use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use meridian_loop::bus::{self, Properties};
use serde::{Deserialize, Serialize};

use crate::{
    model::{BackendError, OfflineUpdateState},
    state_file, tr,
};

use super::{PK_OFFLINE_IFACE, PK_PATH, PK_SERVICE, PackageKitClient, map_dbus_error};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct OfflineAckState {
    pub(super) acknowledged: Option<String>,
}

impl PackageKitClient {
    pub async fn offline_state(&self) -> OfflineUpdateState {
        let props = self
            .bus
            .call_method(
                Some(PK_SERVICE),
                PK_PATH,
                Some(bus::PROPERTIES),
                "GetAll",
                &(PK_OFFLINE_IFACE,),
            )
            .await
            .ok()
            .and_then(|reply| reply.body().deserialize::<(Properties,)>().ok())
            .map(|(props,)| props)
            .unwrap_or_default();

        let prepared = props
            .get("UpdatePrepared")
            .and_then(|val| bool::try_from(val).ok())
            .unwrap_or(false);
        if prepared {
            let count = self
                .bus
                .call_method(
                    Some(PK_SERVICE),
                    PK_PATH,
                    Some(PK_OFFLINE_IFACE),
                    "GetPrepared",
                    &(),
                )
                .await
                .ok()
                .and_then(|reply| reply.body().deserialize::<(Vec<String>,)>().ok())
                .map_or(1, |(items,)| items.len().max(1));
            return OfflineUpdateState::Prepared { count };
        }
        self.read_offline_results().await
    }

    async fn read_offline_results(&self) -> OfflineUpdateState {
        let Ok(reply) = self
            .bus
            .call_method(
                Some(PK_SERVICE),
                PK_PATH,
                Some(PK_OFFLINE_IFACE),
                "GetResults",
                &(),
            )
            .await
        else {
            return OfflineUpdateState::None;
        };
        let Ok((results,)) = reply.body().deserialize::<(Properties,)>() else {
            return OfflineUpdateState::None;
        };
        if results.is_empty() {
            return OfflineUpdateState::None;
        }
        let fingerprint = offline_result_fingerprint(&results);
        let ack_path = offline_ack_path();
        let ack = meridian_loop::off_thread(move || read_offline_ack(&ack_path))
            .await
            .unwrap_or_default();
        if ack.acknowledged.as_deref() == Some(fingerprint.as_str()) {
            return OfflineUpdateState::None;
        }
        let succeeded = results
            .get("Success")
            .and_then(|val| bool::try_from(val).ok())
            .unwrap_or(false);
        if succeeded {
            OfflineUpdateState::CompletedSuccess
        } else {
            let detail = results
                .get("ErrorDetails")
                .and_then(|val| String::try_from(val.try_clone().ok()?).ok())
                .filter(|text| !text.trim().is_empty())
                .unwrap_or_else(|| tr!("offline-update-failed-fallback"));
            OfflineUpdateState::CompletedError(detail)
        }
    }

    pub async fn trigger_offline_update(&self) -> Result<(), BackendError> {
        bus::ask_authorized::<()>(
            &self.bus,
            (PK_SERVICE, PK_PATH, PK_OFFLINE_IFACE),
            "Trigger",
            &("reboot",),
        )
        .await
        .map_err(|err| map_dbus_error(&err))
    }

    pub async fn clear_offline_results(&self) {
        if let Ok(reply) = self
            .bus
            .call_method(
                Some(PK_SERVICE),
                PK_PATH,
                Some(PK_OFFLINE_IFACE),
                "GetResults",
                &(),
            )
            .await
            && let Ok((results,)) = reply.body().deserialize::<(Properties,)>()
            && !results.is_empty()
        {
            let ack = OfflineAckState {
                acknowledged: Some(offline_result_fingerprint(&results)),
            };
            let path = offline_ack_path();
            match meridian_loop::off_thread(move || write_offline_ack(&path, &ack)).await {
                Ok(Ok(())) => {}
                Ok(Err(error)) => {
                    tracing::warn!("could not save offline update acknowledgment: {error}");
                }
                Err(_) => {
                    tracing::warn!("offline update acknowledgment worker panicked");
                }
            }
        }
        if let Err(error) = self
            .bus
            .call_method(
                Some(PK_SERVICE),
                PK_PATH,
                Some(PK_OFFLINE_IFACE),
                "ClearResults",
                &(),
            )
            .await
        {
            tracing::debug!("PackageKit ClearResults skipped: {error}");
        }
    }
}

fn offline_result_fingerprint(results: &Properties) -> String {
    use std::fmt::Write as _;

    let mut keys: Vec<&str> = results.keys().map(String::as_str).collect();
    keys.sort_unstable();
    let mut summary = String::new();
    for key in keys {
        if let Some(val) = results.get(key) {
            let _ = write!(summary, "{key}={val:?};");
        }
    }
    summary
}

fn offline_ack_path() -> PathBuf {
    meridian_dirs::state_home()
        .join("agora")
        .join("offline-result.toml")
}

pub(super) fn read_offline_ack(path: &Path) -> OfflineAckState {
    state_file::read_optional_text(path)
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default()
}

pub(super) fn write_offline_ack(path: &Path, state: &OfflineAckState) -> std::io::Result<()> {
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
