//! JSON encode/decode helpers for complex domain fields and entity payloads.

use crate::error::StoreError;
use serde::{Serialize, de::DeserializeOwned};
use time::OffsetDateTime;

/// Serializes a value to a JSON string.
pub(crate) fn to_json<T: Serialize>(value: &T) -> Result<String, StoreError> {
    Ok(serde_json::to_string(value)?)
}

/// Deserializes a value from a JSON string.
pub(crate) fn from_json<T: DeserializeOwned>(json: &str) -> Result<T, StoreError> {
    Ok(serde_json::from_str(json)?)
}

/// Encodes an [`OffsetDateTime`] as Unix nanoseconds for INTEGER columns.
///
/// Values outside `i64` range are rejected (SQLite INTEGER is 64-bit).
pub(crate) fn time_to_nanos(at: OffsetDateTime) -> Result<i64, StoreError> {
    i64::try_from(at.unix_timestamp_nanos())
        .map_err(|err| StoreError::Internal(format!("timestamp out of range: {err}")))
}

/// Decodes Unix nanoseconds into an [`OffsetDateTime`].
pub(crate) fn nanos_to_time(nanos: i64) -> Result<OffsetDateTime, StoreError> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(nanos))
        .map_err(|err| StoreError::Internal(format!("invalid timestamp nanos {nanos}: {err}")))
}
