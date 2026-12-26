use std::{collections::HashMap, pin::pin};

use futures_util::{StreamExt, future::Either};
use meridian_loop::bus::{self, Properties};
use zbus::zvariant::OwnedValue;

use crate::model::{ActiveJob, BackendError, JobPhase, RepoKind, RepoSource};

use super::{PK_TX_IFACE, ProgressContext, map_pk_error};

const RESTART_SYSTEM: u32 = 4;
const RESTART_SECURITY_SYSTEM: u32 = 6;

pub(super) const EXIT_SUCCESS: u32 = 1;
const EXIT_CANCELLED: u32 = 3;
pub(super) const EXIT_CANCELLED_PRIORITY: u32 = 9;

const STATUS_WAIT: u32 = 1;
const STATUS_DOWNLOAD: u32 = 8;
const STATUS_WAITING_FOR_LOCK: u32 = 30;
const STATUS_WAITING_FOR_AUTH: u32 = 31;

// Bounds signal accumulation against pathological or flooding daemon responses.
const MAX_PK_PACKAGES: usize = 100_000;
const MAX_PK_REPOS: usize = 1024;

#[derive(Default)]
pub(super) struct TxOutcome {
    pub(super) packages: Vec<(u32, String, String)>,
    pub(super) repos: Vec<RepoSource>,
    pub(super) update_details: HashMap<String, UpdateDetailRecord>,
    pub(super) error: Option<(u32, String)>,
    pub(super) exit_code: u32,
}

#[derive(Debug, Clone)]
pub(super) struct UpdateDetailRecord {
    pub(super) changelog: Option<String>,
    pub(super) requires_restart: bool,
}

pub(super) async fn collect_tx_signals(
    tx_signals: impl futures_util::Stream<Item = zbus::Message>,
    prop_signals: impl futures_util::Stream<Item = zbus::Message>,
    owners: impl futures_util::Stream<Item = Option<String>>,
    initial_owner: &str,
    progress: Option<ProgressContext>,
) -> Result<TxOutcome, BackendError> {
    let mut tx_signals = pin!(tx_signals);
    let mut prop_signals = pin!(prop_signals);
    let mut owners = pin!(owners);
    let mut outcome = TxOutcome::default();
    let mut pct: Option<f32> = None;
    let mut allow_cancel = true;
    let mut phase = JobPhase::Downloading;

    loop {
        let signal_fut = futures_util::future::select(tx_signals.next(), prop_signals.next());
        match futures_util::future::select(owners.next(), signal_fut).await {
            Either::Left((owner_update, _)) => match owner_update {
                Some(Some(next)) if next == initial_owner => {}
                _ => {
                    return Err(BackendError::Unavailable(
                        "PackageKit exited during transaction".to_owned(),
                    ));
                }
            },
            Either::Right((Either::Left((Some(msg), _)), _)) => {
                if handle_tx_signal(&msg, &mut outcome) {
                    break;
                }
            }
            Either::Right((Either::Right((Some(msg), _)), _)) => {
                apply_tx_property_change(
                    &msg,
                    &mut pct,
                    &mut allow_cancel,
                    &mut phase,
                    progress.as_ref(),
                );
            }
            Either::Right((Either::Left((None, _)) | Either::Right((None, _)), _)) => break,
        }
    }

    finalize_tx_outcome(outcome)
}

pub(super) fn finalize_tx_outcome(mut outcome: TxOutcome) -> Result<TxOutcome, BackendError> {
    if matches!(outcome.exit_code, EXIT_CANCELLED | EXIT_CANCELLED_PRIORITY) {
        return Err(BackendError::Canceled);
    }
    if let Some((code, details)) = outcome.error.take() {
        return Err(map_pk_error(code, &details));
    }
    if outcome.exit_code == 0 {
        return Err(BackendError::Failed(
            "PackageKit transaction ended unexpectedly".to_owned(),
        ));
    }
    if outcome.exit_code != EXIT_SUCCESS {
        return Err(BackendError::Failed(format!(
            "PackageKit transaction ended with status {}",
            outcome.exit_code
        )));
    }
    Ok(outcome)
}

fn handle_tx_signal(msg: &zbus::Message, outcome: &mut TxOutcome) -> bool {
    let header = msg.header();
    let Some(member) = header.member() else {
        return false;
    };
    match member.as_str() {
        "Package" => {
            if outcome.packages.len() < MAX_PK_PACKAGES
                && let Some((info, pkg_id, summary)) = bus::body::<(u32, String, String)>(msg)
            {
                outcome.packages.push((info, pkg_id, summary));
            }
        }
        "RepoDetail" => {
            if outcome.repos.len() < MAX_PK_REPOS
                && let Some((repo_id, description, enabled)) =
                    bus::body::<(String, String, bool)>(msg)
            {
                let title = if description.trim().is_empty() {
                    repo_id.clone()
                } else {
                    description.clone()
                };
                outcome.repos.push(RepoSource {
                    id: repo_id,
                    title,
                    url: None,
                    description: Some(description),
                    enabled,
                    kind: RepoKind::Native,
                });
            }
        }
        "UpdateDetail" => {
            type UpdateDetailTuple = (
                String,
                Vec<String>,
                Vec<String>,
                Vec<String>,
                Vec<String>,
                Vec<String>,
                u32,
                String,
                String,
                u32,
                String,
                String,
            );
            if let Some(detail) = bus::body::<UpdateDetailTuple>(msg) {
                let changelog = if detail.7.trim().is_empty() {
                    (!detail.8.trim().is_empty()).then_some(detail.8)
                } else {
                    Some(detail.7)
                };
                let requires_restart = matches!(detail.6, RESTART_SYSTEM | RESTART_SECURITY_SYSTEM);
                outcome.update_details.insert(
                    detail.0,
                    UpdateDetailRecord {
                        changelog,
                        requires_restart,
                    },
                );
            }
        }
        "ErrorCode" => {
            if let Some((code, details)) = bus::body::<(u32, String)>(msg) {
                outcome.error = Some((code, details));
            }
        }
        "Finished" => {
            if let Some((exit, _runtime)) = bus::body::<(u32, u32)>(msg) {
                outcome.exit_code = exit;
            }
            return true;
        }
        "Destroy" => {
            return true;
        }
        _ => {}
    }
    false
}

fn apply_tx_property_change(
    msg: &zbus::Message,
    pct: &mut Option<f32>,
    allow_cancel: &mut bool,
    phase: &mut JobPhase,
    progress: Option<&ProgressContext>,
) {
    let Some((iface, changed, _)) = bus::body::<(String, Properties, Vec<String>)>(msg) else {
        return;
    };
    if iface != PK_TX_IFACE {
        return;
    }
    if let Some(val) = changed.get("Percentage").and_then(as_u32) {
        *pct = (val <= 100).then(|| (val as f32) / 100.0);
    }
    if let Some(val) = changed
        .get("AllowCancel")
        .and_then(|v| bool::try_from(v).ok())
    {
        *allow_cancel = val;
    }
    if let Some(status) = changed.get("Status").and_then(as_u32) {
        *phase = map_pk_status_phase(status);
    }
    if let Some(ctx) = progress
        && !ctx.is_canceled()
    {
        (ctx.on_update)(ActiveJob {
            id: ctx.job_id,
            target_key: ctx.target_key.clone(),
            title: ctx.title.clone(),
            kind: ctx.kind,
            phase: *phase,
            progress: *pct,
            status_text: ctx.title.clone(),
            allow_cancel: *allow_cancel,
        });
    }
}

pub(super) fn map_pk_status_phase(status: u32) -> JobPhase {
    match status {
        STATUS_WAIT | STATUS_WAITING_FOR_LOCK => JobPhase::Queued,
        STATUS_DOWNLOAD => JobPhase::Downloading,
        STATUS_WAITING_FOR_AUTH => JobPhase::Authorizing,
        _ => JobPhase::Applying,
    }
}

fn as_u32(val: &OwnedValue) -> Option<u32> {
    u32::try_from(val).ok()
}
