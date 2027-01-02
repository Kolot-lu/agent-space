//! Moving a project between devices (contract `project-move` v1).
//!
//! The commands are part of the protocol already; the services behind them land task by task.
//! Until then each answers with a plain "not available yet" so an app talking to this daemon
//! can say so instead of failing oddly.

use super::{Handler, failure};
use kas_app::AppError;
use kas_protocol::Outcome;

impl Handler {
    /// Answer of a project-move command whose service is not built yet.
    pub(super) fn project_move_not_ready(&self, command: &'static str) -> Outcome {
        let _ = self;
        failure(AppError::Validation(format!(
            "{command}: moving projects between devices is not available on this device yet; \
             update KAS on it"
        )))
    }
}
