//! Read-model types and pure aggregation for per-model task stats.

mod aggregate;
mod size;
#[cfg(test)]
mod tests;
mod window;

pub use aggregate::{
    HINT_FIRST_PASS_GAP, HINT_MIN_TASKS, HINT_TOKEN_RATIO, ModelHint, ModelStats, ModelStatsRow,
    SizeDurations, TaskSample, aggregate,
};
pub use size::size_bucket;
pub use window::StatsWindow;
