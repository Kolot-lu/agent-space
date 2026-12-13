//! Time conversions for wire DTOs.

use kas_protocol::UnixMillis;
use time::OffsetDateTime;

pub(super) fn unix_millis(at: OffsetDateTime) -> UnixMillis {
    let millis = at.unix_timestamp().saturating_mul(1000) + i64::from(at.nanosecond() / 1_000_000);
    UnixMillis(millis)
}
