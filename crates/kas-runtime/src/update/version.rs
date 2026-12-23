//! `MAJOR.MINOR.PATCH` versions. Pre-release and build suffixes are never offered.

use crate::RuntimeError;
use std::fmt;
use std::str::FromStr;

/// A plain three-part version; ordering is numeric per part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    /// Major part.
    pub major: u64,
    /// Minor part.
    pub minor: u64,
    /// Patch part.
    pub patch: u64,
}

impl Version {
    /// Parses `1.2.3`. Rejects a `v` prefix, pre-release or build suffixes, signs, spaces,
    /// leading zeros and any other part count.
    pub fn parse(text: &str) -> Result<Self, RuntimeError> {
        let bad =
            || RuntimeError::message(format!("not a plain MAJOR.MINOR.PATCH version: {text:?}"));
        let mut parts = text.split('.');
        let mut next = || -> Result<u64, RuntimeError> {
            let part = parts.next().ok_or_else(bad)?;
            let digits_only = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
            if !digits_only || (part.len() > 1 && part.starts_with('0')) {
                return Err(bad());
            }
            part.parse().map_err(|_| bad())
        };
        let version = Self {
            major: next()?,
            minor: next()?,
            patch: next()?,
        };
        if parts.next().is_some() {
            return Err(bad());
        }
        Ok(version)
    }
}

impl FromStr for Version {
    type Err = RuntimeError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}
