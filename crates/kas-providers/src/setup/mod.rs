//! Provider install detection, auth parsing and launch environment.

mod auth;
mod detect;
mod install;
pub(crate) mod launch;
mod port;
mod probe;
mod resolve;

pub use auth::CliProviderAuth;
pub use auth::{allows_sign_in_url, extract_https_url};
pub use detect::{SearchRoots, find_provider_cli};
pub use install::{ProviderInstallPlanner, extract_cursor_agent_url, host_platform};
pub use launch::ProviderLaunchPrep;
pub use port::ProfileProviderSetup;

pub(crate) use resolve::resolve_chosen_or_existing;
