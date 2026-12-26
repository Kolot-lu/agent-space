//! Daemon self-update adapters: release feed, installer, state file, startup and rollback.

mod boot;
mod bundle;
mod feed;
mod installer;
mod keep_running;
mod keys;
mod lock;
mod options;
mod state_file;
mod wire;

pub use boot::{
    StoreUnavailable, after_recovery, begin, compose_with_rollback, restart_now,
    rollback_and_restart, spawn_scheduler, start_background, store_failed, watch_health,
};
pub use feed::HttpReleaseFeed;
pub use installer::{ExeInstaller, RestartRequest};
pub use keep_running::{save as save_keep_running, take as take_keep_running};
pub use keys::UPDATE_KEYS;
pub use lock::{DataDirLock, LOCK_FILE};
pub use options::{DEFAULT_FEED, FEED_ENV, HEALTH_DELAY, UpdateOptions};
pub use state_file::{JsonStateFile, STATE_FILE};
pub use wire::UpdateRuntime;
pub(crate) use wire::{Inputs, build};
