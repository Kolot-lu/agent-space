//! Deterministic onboarding findings. Data only; detectors live in `kas-index`.

mod findings;

pub use findings::{
    CommandFound, CommandKind, EnvFileFound, GitInfo, McpConfigFound, PlanFileFound, RepoFindings,
    RuleFileFound, SkillFound, StackItem, StackKind,
};
