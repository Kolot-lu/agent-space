//! Provider install detection, auth parsing and launch environment.

mod auth;
mod detect;
mod launch;
mod port;
mod probe;
mod resolve;

pub use detect::SearchRoots;
pub use launch::ProviderLaunchPrep;
pub use port::ProfileProviderSetup;

pub(crate) use resolve::resolve_chosen_or_existing;
