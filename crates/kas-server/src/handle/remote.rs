//! Remote device management commands (full or local sessions only).

use super::{Handler, done, failure, mapped};
use crate::mapping;
use kas_app::AppResult;
use kas_protocol::{Command, CommandOutput, Outcome};

impl Handler {
    /// Handles remote-device commands. Returns `None` when `command` is not one of them.
    pub(super) async fn handle_remote_command(&self, command: &Command) -> Option<Outcome> {
        Some(match command {
            Command::ListPairedClients => self.list_paired_clients().await,
            Command::RevokeClient { key } => self.revoke_client(key).await,
            Command::SetDevicePermission { key, permission } => {
                self.set_device_permission(key, *permission).await
            }
            Command::CreatePairingCode { permission, name } => {
                self.create_pairing_code(*permission, name.clone())
            }
            Command::ListRemoteAudit { limit, client } => {
                self.list_remote_audit(*limit, client.as_deref()).await
            }
            Command::BrowseDirs { path } => self.browse_dirs(path.clone()).await,
            Command::CloneRepo { url, into } => self.clone_repo(url.clone(), into.clone()).await,
            Command::CreateDir { parent, name } => {
                self.create_dir(parent.clone(), name.clone()).await
            }
            _ => return None,
        })
    }

    pub(super) async fn list_paired_clients(&self) -> Outcome {
        mapped(self.remote.list_clients().await, |clients| {
            CommandOutput::PairedClients {
                clients: clients.iter().map(mapping::paired_client).collect(),
            }
        })
    }

    pub(super) async fn revoke_client(&self, key: &str) -> Outcome {
        match mapping::parse_client_key(key) {
            Ok(key) => unit(self.remote.revoke(&key).await),
            Err(error) => Outcome::Failure { error },
        }
    }

    pub(super) async fn set_device_permission(
        &self,
        key: &str,
        permission: kas_protocol::DevicePermission,
    ) -> Outcome {
        match mapping::parse_client_key(key) {
            Ok(key) => unit(
                self.remote
                    .set_permission(&key, mapping::permission_from_wire(permission))
                    .await,
            ),
            Err(error) => Outcome::Failure { error },
        }
    }

    pub(super) fn create_pairing_code(
        &self,
        permission: kas_protocol::DevicePermission,
        name: Option<String>,
    ) -> Outcome {
        let created = self
            .remote
            .create_code(mapping::permission_from_wire(permission), name);
        Outcome::Success {
            output: CommandOutput::PairingCode {
                code: mapping::pairing_code(&created),
            },
        }
    }

    pub(super) async fn list_remote_audit(&self, limit: u32, client: Option<&str>) -> Outcome {
        let key = match client.map(mapping::parse_client_key).transpose() {
            Ok(key) => key,
            Err(error) => return Outcome::Failure { error },
        };
        mapped(
            self.remote
                .list_audit(limit.min(super::MAX_LIST_LIMIT_U32), key.as_ref())
                .await,
            |entries| CommandOutput::RemoteAudit {
                entries: entries.iter().map(mapping::audit_entry).collect(),
            },
        )
    }
}

fn unit(result: AppResult<()>) -> Outcome {
    match result {
        Ok(()) => done(),
        Err(err) => failure(err),
    }
}
