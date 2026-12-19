//! Wall-clock Unix seconds shared by backup timestamps.

use std::time::{SystemTime, UNIX_EPOCH};

/// Current Unix time in whole seconds, saturating at [`i64::MAX`].
pub(crate) fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}
