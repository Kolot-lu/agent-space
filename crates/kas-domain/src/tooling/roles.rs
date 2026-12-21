//! Role assignment for an MCP server or a skill.

use crate::{DomainError, RoleName};
use serde::{Deserialize, Serialize};

/// Which roles may use a server or a skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RoleFilterDe", into = "RoleFilterDe")]
pub enum RoleFilter {
    /// Every role.
    All,
    /// An explicit non-empty list of roles.
    Roles(Vec<RoleName>),
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum RoleFilterDe {
    All,
    Roles { roles: Vec<RoleName> },
}

impl RoleFilter {
    /// Builds a filter. [`Self::Roles`] must be non-empty.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `Roles` is empty.
    pub fn new(filter: Self) -> Result<Self, DomainError> {
        if matches!(&filter, Self::Roles(roles) if roles.is_empty()) {
            return Err(DomainError::Invalid {
                field: "roles",
                reason: "must not be empty",
            });
        }
        Ok(filter)
    }

    /// Whether `role` is allowed by this filter.
    #[must_use]
    pub fn matches(&self, role: &RoleName) -> bool {
        match self {
            Self::All => true,
            Self::Roles(roles) => roles.iter().any(|item| item == role),
        }
    }
}

impl TryFrom<RoleFilterDe> for RoleFilter {
    type Error = DomainError;

    fn try_from(value: RoleFilterDe) -> Result<Self, Self::Error> {
        match value {
            RoleFilterDe::All => Ok(Self::All),
            RoleFilterDe::Roles { roles } => Self::new(Self::Roles(roles)),
        }
    }
}

impl From<RoleFilter> for RoleFilterDe {
    fn from(value: RoleFilter) -> Self {
        match value {
            RoleFilter::All => Self::All,
            RoleFilter::Roles(roles) => Self::Roles { roles },
        }
    }
}
