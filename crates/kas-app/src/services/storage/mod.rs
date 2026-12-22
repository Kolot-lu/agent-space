//! Project storage zone, accounting, cleanup and the Auto timer.

mod classify;
mod cleanup;
mod command_logs;
mod disk;
mod scan;
mod screen;
mod service;
mod zone;

pub use screen::LastAutoCleanup;
pub use service::{StorageDeps, StorageService, resolve_zone};
pub(crate) use zone::ensure_zone;
