//! Live ACP session handle and its command loop.

#[path = "loop.rs"]
mod command_loop;
mod error;
mod handle;
mod refresh;
mod steer;

pub(super) use command_loop::{SessionLoopCtx, session_command_loop};
pub(crate) use error::acp_error_message;
pub(super) use handle::{AcpSession, LimitContext, SessionCommand, stop_process};
pub(super) use steer::SteeringFlag;
