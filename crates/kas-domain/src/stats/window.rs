//! Time window for model-stats reads.

use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, UtcOffset};

/// Inclusive start window for finished tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatsWindow {
    /// The last seven local days, including today.
    Last7Days,
    /// The last thirty local days, including today.
    Last30Days,
    /// Lifetime of the scope.
    All,
}

impl StatsWindow {
    /// Inclusive start of this window in local time, as UTC.
    #[must_use]
    pub fn start(self, now: OffsetDateTime, tz: UtcOffset) -> OffsetDateTime {
        match self {
            Self::All => OffsetDateTime::UNIX_EPOCH,
            Self::Last7Days => local_day_start(now, tz) - time::Duration::days(6),
            Self::Last30Days => local_day_start(now, tz) - time::Duration::days(29),
        }
    }
}

fn local_day_start(now: OffsetDateTime, tz: UtcOffset) -> OffsetDateTime {
    let local = now.to_offset(tz);
    local.date().midnight().assume_offset(tz)
}
