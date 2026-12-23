//! Agent session lifecycle policy: sleep idle agents, cap live sessions.

mod decision;
mod listen;
mod service;

pub use service::{SessionPorts, SessionService};
