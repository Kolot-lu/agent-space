//! Per-project autonomy policy, stop conditions and resume.

mod budget;
mod hooks;
mod listen;
mod service;
mod stop;

pub use service::{AutonomyService, AutonomySnapshot};
