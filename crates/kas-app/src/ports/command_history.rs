//! What past runs of a command cost, so a small command can be told from a heavy one.

use crate::AppResult;
use kas_domain::ProjectId;
use time::{Duration, OffsetDateTime};

/// Runs kept for each command of a project.
pub const COMMAND_HISTORY_KEEP: usize = 5;
/// Runs older than this are dropped when a new one is recorded.
pub const COMMAND_HISTORY_MAX_AGE: Duration = Duration::days(30);

/// The cost of one run that ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunSample {
    /// When the run ended.
    pub at: OffsetDateTime,
    /// Time from start to end.
    pub duration: Duration,
    /// Peak resident memory of the process tree; `None` when no sample was taken.
    pub peak_rss_bytes: Option<u64>,
    /// Whether the command exited with code 0.
    pub succeeded: bool,
}

/// Run costs by project and command signature. A signature is a hash: no command line,
/// environment value or output is stored.
#[async_trait::async_trait]
pub trait CommandHistoryRepo: Send + Sync {
    /// The kept runs of one command, newest first.
    ///
    /// # Errors
    /// Storage failures.
    async fn recent(&self, project: ProjectId, signature: &str) -> AppResult<Vec<RunSample>>;

    /// Adds a run, keeps the newest [`COMMAND_HISTORY_KEEP`] of its command and drops runs
    /// older than [`COMMAND_HISTORY_MAX_AGE`].
    ///
    /// # Errors
    /// Storage failures.
    async fn record(&self, project: ProjectId, signature: &str, sample: RunSample)
    -> AppResult<()>;
}
