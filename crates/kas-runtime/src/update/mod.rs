//! Building blocks of the daemon self-update: verify the release feed, unpack and smoke-test the
//! new binary, swap it in with one previous copy kept, roll back, and restart.
//!
//! Nothing here talks to the network: callers pass bytes and paths.

mod os;
mod restart;
mod smoke;
mod sums;
mod swap;
mod unpack;
mod version;

#[cfg(test)]
mod restart_tests;
#[cfg(test)]
mod smoke_tests;
#[cfg(test)]
mod sums_tests;
#[cfg(test)]
mod swap_tests;
#[cfg(test)]
mod unpack_tests;
#[cfg(test)]
mod version_tests;

pub use os::Os;
pub use restart::{
    RestartEnv, RestartPlan, SUPERVISED_ENV, SUPERVISED_EXIT_CODE, SUPERVISED_FLAG, perform,
    restart_plan,
};
pub use smoke::{SMOKE_TIMEOUT, smoke_test};
pub use sums::{
    MAX_ARCHIVE_BYTES, MAX_SIGNATURE_BYTES, MAX_SUMS_BYTES, ReleaseFile, pick_archive,
    verify_signature,
};
pub use swap::{
    LOCK_STALE_AFTER, UpdateLock, can_install, cleanup_after_start, previous_path, resolve_exe,
    rollback, swap,
};
pub use unpack::{stage_archive, staged_path};
pub use version::Version;
