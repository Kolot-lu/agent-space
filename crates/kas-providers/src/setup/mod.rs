//! Provider install detection, auth parsing and launch environment.

mod auth;
mod detect;
mod install;
mod launch;
mod port;
mod probe;
mod resolve;

pub use detect::SearchRoots;
pub use install::{ProviderInstallPlanner, extract_cursor_agent_url, host_platform};
pub use launch::ProviderLaunchPrep;
pub use port::ProfileProviderSetup;

pub(crate) use resolve::resolve_chosen_or_existing;
