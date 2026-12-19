//! JSON encode/decode helpers for complex domain fields and entity payloads.

use crate::error::StoreError;
use kas_app::AppResult;
use serde::{Serialize, de::DeserializeOwned};
use std::str::FromStr;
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

/// Encodes a slice of displayable ids as a JSON string array.
pub(crate) fn encode_id_list<T: ToString>(ids: &[T]) -> AppResult<String> {
    let text: Vec<String> = ids.iter().map(ToString::to_string).collect();
    serde_json::to_string(&text).map_err(|err| kas_app::AppError::Storage(err.to_string()))
}

/// Decodes a JSON string array of ids.
pub(crate) fn decode_id_list<T>(raw: &str) -> AppResult<Vec<T>>
where
    T: FromStr,
    T::Err: Into<kas_app::AppError>,
{
    let ids: Vec<String> =
        serde_json::from_str(raw).map_err(|err| kas_app::AppError::Storage(err.to_string()))?;
    ids.into_iter()
        .map(|id| id.parse::<T>().map_err(Into::into))
        .collect()
}
