//! Task size and hour estimates used by plan roll-up and forecast.

use crate::DomainError;
use serde::{Deserialize, Deserializer, Serialize};

/// Inclusive upper bound for an hour estimate.
const HOURS_MAX: f64 = 1000.0;
/// Hours assigned to a small task.
const HOURS_S: f64 = 2.0;
/// Hours assigned to a medium task.
const HOURS_M: f64 = 6.0;
/// Hours assigned to a large task.
const HOURS_L: f64 = 16.0;

/// T-shirt size of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskSize {
    /// About two hours.
    S,
    /// About six hours.
    M,
    /// About sixteen hours.
    L,
}

impl TaskSize {
    /// Hours this size stands for.
    #[must_use]
    pub const fn hours(self) -> f64 {
        match self {
            Self::S => HOURS_S,
            Self::M => HOURS_M,
            Self::L => HOURS_L,
        }
    }
}

/// Coordinator estimate: a size or an hour value in `(0, 1000]`.
///
/// Serde shapes: `{"size":"m"}` or `{"hours":3.5}`.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Estimate {
    /// Size bucket.
    Size(TaskSize),
    /// Explicit hours in `(0, 1000]`.
    Hours(f64),
}

impl PartialEq for Estimate {
    fn eq(&self, other: &Self) -> bool {
        match (*self, *other) {
            (Self::Size(left), Self::Size(right)) => left == right,
            (Self::Hours(left), Self::Hours(right)) => left.to_bits() == right.to_bits(),
            _ => false,
        }
    }
}

impl Eq for Estimate {}

impl Estimate {
    /// Builds an hour estimate.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `hours` is not finite or not in `(0, 1000]`.
    pub fn from_hours(hours: f64) -> Result<Self, DomainError> {
        validate_hours(hours)?;
        Ok(Self::Hours(hours))
    }

    /// Hours this estimate stands for: S = 2, M = 6, L = 16, or the stored hours.
    #[must_use]
    pub fn hours(&self) -> f64 {
        match *self {
            Self::Size(size) => size.hours(),
            Self::Hours(hours) => hours,
        }
    }
}

impl<'de> Deserialize<'de> for Estimate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Raw {
            Size(TaskSize),
            Hours(f64),
        }
        match Raw::deserialize(deserializer)? {
            Raw::Size(size) => Ok(Self::Size(size)),
            Raw::Hours(hours) => Self::from_hours(hours).map_err(serde::de::Error::custom),
        }
    }
}

fn validate_hours(hours: f64) -> Result<(), DomainError> {
    if hours.is_finite() && hours > 0.0 && hours <= HOURS_MAX {
        Ok(())
    } else {
        Err(DomainError::Invalid {
            field: "estimate",
            reason: "hours must be in (0, 1000]",
        })
    }
}
