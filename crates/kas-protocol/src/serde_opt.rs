//! Helpers for optional-nullable wire fields.

use serde::{Deserialize, Deserializer};

/// Distinguishes omitted (`None`) from JSON `null` (`Some(None)`).
#[allow(clippy::option_option)]
pub(crate) fn deserialize_optional_nullable<'de, D, T>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Some(Option::<T>::deserialize(deserializer)?))
}
