//! Provider setup: install detection, chosen binary, API keys, installs and sign-in.

mod busy_job;
mod classify;
mod install;
mod service;
mod shared_probe;
mod sign_in;
mod status_overlay;
mod stubs;
mod vault_open;

use std::path::Path;

pub use install::{ADAPTER_ONLY_DIR, download_adapter};
pub use service::{ProviderInstallPorts, ProviderSetupService};
pub use sign_in::ProviderAuthPorts;

/// Shared path check used by classify.
pub(crate) fn path_is_app_managed(path: &Path, providers_root: &Path) -> bool {
    install::is_under_providers_root(path, providers_root)
}
