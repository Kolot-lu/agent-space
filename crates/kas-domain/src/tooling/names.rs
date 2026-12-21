//! Validated MCP server and skill names.

use crate::DomainError;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

const NAME_MAX: usize = 40;

/// MCP server name: `[a-z0-9][a-z0-9_-]{0,39}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct McpServerName(String);

/// Skill name: same charset as [`McpServerName`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SkillName(String);

impl McpServerName {
    /// Validates and wraps the name.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the name fails the charset.
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        wrap_name("mcp_server_name", value.into()).map(Self)
    }

    /// Returns the inner string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl SkillName {
    /// Validates and wraps the name.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the name fails the charset.
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        wrap_name("skill_name", value.into()).map(Self)
    }

    /// Returns the inner string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl Display for McpServerName {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.0, f)
    }
}

impl Display for SkillName {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.0, f)
    }
}

impl TryFrom<String> for McpServerName {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<String> for SkillName {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<McpServerName> for String {
    fn from(value: McpServerName) -> Self {
        value.0
    }
}

impl From<SkillName> for String {
    fn from(value: SkillName) -> Self {
        value.0
    }
}

fn wrap_name(field: &'static str, value: String) -> Result<String, DomainError> {
    if is_tool_name(&value) {
        Ok(value)
    } else {
        Err(DomainError::Invalid {
            field,
            reason: "must match [a-z0-9][a-z0-9_-]{0,39}",
        })
    }
}

fn is_tool_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    value.len() <= NAME_MAX
        && (first.is_ascii_lowercase() || first.is_ascii_digit())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}
