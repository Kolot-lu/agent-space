//! Deterministic onboarding findings. Data only; detectors live in `kas-index`.

mod findings;
mod icons;

pub use findings::{
    CommandFound, CommandKind, EnvFileFound, EnvSkipReason, GitInfo, McpConfigFound, PlanFileFound,
    RepoFindings, RuleFileFound, SkillFound, StackItem, StackKind,
};
pub use icons::{IconFormat, IconFound};
