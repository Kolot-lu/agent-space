//! Daemon self-update adapters: release feed, installer, state file, startup and rollback.

mod boot;
mod feed;
mod installer;
mod keys;
mod options;
mod state_file;
mod wire;

pub use boot::{
    StoreUnavailable, after_recovery, begin, compose_with_rollback, restart_now,
    rollback_and_restart, spawn_scheduler, start_background, store_failed, watch_health,
};
pub use feed::HttpReleaseFeed;
pub use installer::{ExeInstaller, RestartRequest};
pub use keys::UPDATE_KEYS;
pub use options::{DEFAULT_FEED, FEED_ENV, HEALTH_DELAY, UpdateOptions};
pub use state_file::{JsonStateFile, STATE_FILE};
pub use wire::UpdateRuntime;
pub(crate) use wire::{Inputs, build};
