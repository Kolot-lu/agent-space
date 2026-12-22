//! GitHub / GitLab connection settings, repo slugs and forge links.

mod link;
mod options;
mod settings;
mod slug;
#[cfg(test)]
mod tests;

pub use link::{CiState, ForgeLink, ForgeLinkKind, NewForgeLink, PrState, RestoreForgeLink};
pub use options::{ForgeOption, ForgeOptions};
pub use settings::{ForgeConnection, ForgeKind, ForgeRepoMap, ForgeSettings};
pub use slug::ForgeSlug;

/// Seconds between forge poll cycles.
pub const FORGE_POLL_SECS: u64 = 60;
/// Upper bound of poll backoff after errors or rate limits.
pub const FORGE_POLL_MAX_SECS: u64 = 900;
/// Maximum fix tasks created from one pull request.
pub const MAX_FIX_TASKS_PER_PR: u32 = 20;
