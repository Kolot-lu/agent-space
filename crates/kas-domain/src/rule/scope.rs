//! Rule scope: project, role, plan module, or file glob.

use super::RuleGlob;
use crate::{DomainError, PlanNodeId, RoleName};
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// Where a rule applies.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RuleScope {
    /// Every task in the project.
    Project,
    /// Tasks assigned to this role.
    Role(RoleName),
    /// Tasks whose nodes (or ancestors) include this plan node.
    Module(PlanNodeId),
    /// Tasks whose spec files match this glob.
    Glob(RuleGlob),
}

impl RuleScope {
    fn parse_prefixed(value: &str) -> Result<Self, DomainError> {
        let Some((kind, rest)) = value.split_once(':') else {
            return Err(invalid_scope("expected project, role:, module: or glob:"));
        };
        match kind {
            "role" => RoleName::new(rest).map(Self::Role),
            "module" => rest.parse::<PlanNodeId>().map(Self::Module),
            "glob" => RuleGlob::new(rest).map(Self::Glob),
            _ => Err(invalid_scope("expected project, role:, module: or glob:")),
        }
    }
}

impl Display for RuleScope {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Project => f.write_str("project"),
            Self::Role(name) => write!(f, "role:{name}"),
            Self::Module(id) => write!(f, "module:{id}"),
            Self::Glob(glob) => write!(f, "glob:{glob}"),
        }
    }
}

impl FromStr for RuleScope {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value == "project" {
            Ok(Self::Project)
        } else {
            Self::parse_prefixed(value)
        }
    }
}

fn invalid_scope(reason: &'static str) -> DomainError {
    DomainError::Invalid {
        field: "scope",
        reason,
    }
}
