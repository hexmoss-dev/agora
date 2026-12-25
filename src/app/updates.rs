use crate::{
    backend::BackendCommand,
    model::{OfflineUpdateState, RuntimeEntry},
};

use super::{ActiveModal, Agora, Message};

impl Agora {
    pub(super) fn handle_updates(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::RefreshUpdates => {
                if !self.network_online || self.checking_updates {
                    return None;
                }
                self.checking_updates = true;
                self.updates_rev = self.updates_rev.wrapping_add(1);
                self.backend
                    .send(BackendCommand::RefreshUpdates { force: true });
                None
            }
            Message::UpdateItem(update_id) => {
                self.backend.send(BackendCommand::UpdateItem {
                    update_id,
                    native_offline: self.prefs.native_offline_updates,
                });
                None
            }
            Message::UpdateAll => {
                self.backend.send(BackendCommand::UpdateAll {
                    native_offline: self.prefs.native_offline_updates,
                });
                None
            }
            Message::UpdateSystemGroup => {
                self.backend.send(BackendCommand::UpdateSystemGroup {
                    native_offline: self.prefs.native_offline_updates,
                });
                None
            }
            Message::RequestOfflineRestart => {
                if let OfflineUpdateState::Prepared { count } = self.offline_state {
                    self.modal = ActiveModal::ConfirmOfflineRestart { count };
                }
                None
            }
            Message::ConfirmOfflineRestart => {
                self.backend.send(BackendCommand::TriggerOfflineReboot);
                None
            }
            Message::DismissOfflineResult => {
                self.offline_state = OfflineUpdateState::None;
                self.updates_rev = self.updates_rev.wrapping_add(1);
                self.backend.send(BackendCommand::DismissOfflineResult);
                None
            }
            Message::RequestRemoveUnusedRuntimes => {
                let (count, bytes) = RuntimeEntry::unused_summary(&self.runtimes);
                if !self.is_removing_unused() && count > 0 {
                    self.modal = ActiveModal::ConfirmRemoveUnused { count, bytes };
                }
                None
            }
            Message::ConfirmRemoveUnusedRuntimes => {
                if matches!(self.modal, ActiveModal::ConfirmRemoveUnused { .. }) {
                    self.modal = ActiveModal::None;
                    if !self.is_removing_unused() && self.has_unused_runtimes() {
                        self.backend.send(BackendCommand::RemoveUnusedRuntimes);
                    }
                }
                None
            }
            other => Some(other),
        }
    }
}
