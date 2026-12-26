//! Per-session permission check and audit in front of command dispatch.

use super::{Handler, failure};
use crate::mapping;
use kas_app::RemoteAudit;
use kas_domain::{ClientKey, DevicePermission};
use kas_protocol::{ApiError, Command, ErrorCode, Outcome};

/// Who is on the other end of an authenticated `/ui` connection.
#[derive(Debug, Clone)]
pub(crate) enum Session {
    /// Local token session: every command.
    Local {
        /// The UI app (client `kas-ui`), as opposed to a CLI command.
        app: bool,
    },
    /// Paired device: permission is re-read for every command.
    Device {
        /// Device public key.
        key: ClientKey,
        /// Device label.
        name: String,
    },
}

impl Handler {
    /// Runs `command` after the session check; mutating device commands are audited.
    pub(crate) async fn handle_session(&self, session: &Session, command: Command) -> Outcome {
        let Session::Device { key, name } = session else {
            return self.handle(command).await;
        };
        let Ok(permission) = self.remote.authorize(key).await else {
            return Outcome::Failure {
                error: mapping::unauthorized(),
            };
        };
        if command.is_read_only() {
            return self.handle(command).await;
        }
        let variant = command.name();
        if permission == DevicePermission::ViewOnly {
            self.audit(key, name, variant, false).await;
            return Outcome::Failure {
                error: ApiError {
                    code: ErrorCode::Forbidden,
                    message: "this device is view-only".into(),
                },
            };
        }
        let outcome = self.handle(command).await;
        self.audit(
            key,
            name,
            variant,
            matches!(outcome, Outcome::Success { .. }),
        )
        .await;
        outcome
    }

    async fn audit(&self, key: &ClientKey, name: &str, command: &str, ok: bool) {
        let event = RemoteAudit {
            key: *key,
            name,
            command,
            ok,
        };
        if let Err(err) = self.remote.record(event).await {
            // The command already ran; losing one audit row must not fail the response.
            tracing::warn!(error = %failure_text(err), "remote audit write failed");
        }
    }
}

fn failure_text(err: kas_app::AppError) -> String {
    match failure(err) {
        Outcome::Failure { error } => error.message,
        Outcome::Success { .. } => String::new(),
    }
}
