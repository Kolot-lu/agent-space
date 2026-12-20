//! Check kinds and validated references that can enforce a rule.

use crate::DomainError;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

const REFERENCE_MAX_CHARS: usize = 200;

const HOOK_NAMES: &[&str] = &[
    "pre-commit",
    "commit-msg",
    "pre-push",
    "prepare-commit-msg",
    "post-merge",
];

/// Daemon-side check that can run before a task completes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DaemonCheck {
    /// Changed files stay inside the task's owned paths.
    OwnedPathsOnly,
    /// A passing test run happened since the task started.
    TestsPass,
}

impl DaemonCheck {
    fn as_str(self) -> &'static str {
        match self {
            Self::OwnedPathsOnly => "owned_paths_only",
            Self::TestsPass => "tests_pass",
        }
    }
}

impl Display for DaemonCheck {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DaemonCheck {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "owned_paths_only" => Ok(Self::OwnedPathsOnly),
            "tests_pass" => Ok(Self::TestsPass),
            _ => Err(invalid_check("must be a known daemon check id")),
        }
    }
}

/// Kind of automated check that can enforce a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckKind {
    /// Git hook.
    GitHook,
    /// Linter or clippy configuration.
    LintConfig,
    /// CI workflow step.
    CiStep,
    /// Daemon-side check before a task completes.
    Daemon,
}

/// Pointer to a check that enforces a rule.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RuleCheck {
    /// Check kind.
    pub kind: CheckKind,
    /// Location or identifier of the check.
    pub reference: String,
}

impl RuleCheck {
    /// Checks that [`Self::reference`] follows the rules for [`Self::kind`].
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the reference is empty, too long, not
    /// repo-relative, or does not match the kind's format.
    pub fn validate(&self) -> Result<(), DomainError> {
        let reference = self.trimmed();
        validate_common(reference)?;
        match self.kind {
            CheckKind::GitHook => validate_git_hook(reference),
            CheckKind::LintConfig => validate_lint_config(reference),
            CheckKind::CiStep => validate_ci_step(reference),
            CheckKind::Daemon => reference.parse::<DaemonCheck>().map(|_| ()),
        }
    }

    /// Repo path for file-backed kinds, otherwise `None`.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        let reference = self.trimmed();
        match self.kind {
            CheckKind::Daemon => None,
            CheckKind::GitHook if is_hook_name(reference) => None,
            CheckKind::LintConfig | CheckKind::CiStep => path_before_hash(reference),
            CheckKind::GitHook => nonempty(reference),
        }
    }

    /// Parsed daemon check when [`Self::kind`] is [`CheckKind::Daemon`].
    #[must_use]
    pub fn daemon(&self) -> Option<DaemonCheck> {
        match self.kind {
            CheckKind::Daemon => self.trimmed().parse().ok(),
            CheckKind::GitHook | CheckKind::LintConfig | CheckKind::CiStep => None,
        }
    }

    fn trimmed(&self) -> &str {
        self.reference.trim()
    }
}

/// Trims references, validates each check and rejects duplicates.
pub(super) fn prepare_checks(checks: Vec<RuleCheck>) -> Result<Vec<RuleCheck>, DomainError> {
    let mut prepared = Vec::with_capacity(checks.len());
    for mut check in checks {
        let reference = check.reference.trim().to_owned();
        check.reference = reference;
        check.validate()?;
        if prepared.iter().any(|seen| seen == &check) {
            return Err(invalid_check("must not contain duplicate checks"));
        }
        prepared.push(check);
    }
    Ok(prepared)
}

fn validate_common(reference: &str) -> Result<(), DomainError> {
    let len = reference.chars().count();
    if len == 0 {
        return Err(invalid_check("must not be empty"));
    }
    if len > REFERENCE_MAX_CHARS {
        return Err(invalid_check("must be at most 200 characters"));
    }
    if reference.starts_with('/') {
        return Err(invalid_check("must not start with `/`"));
    }
    if reference.contains("..") {
        return Err(invalid_check("must not contain `..`"));
    }
    Ok(())
}

fn validate_git_hook(reference: &str) -> Result<(), DomainError> {
    if is_hook_name(reference) {
        Ok(())
    } else {
        validate_repo_path(reference)
    }
}

fn validate_lint_config(reference: &str) -> Result<(), DomainError> {
    let Some((path, key)) = reference.split_once('#') else {
        return validate_repo_path(reference);
    };
    validate_repo_path(path)?;
    if key.is_empty() {
        Err(invalid_check("must name a key after `#`"))
    } else {
        Ok(())
    }
}

fn validate_ci_step(reference: &str) -> Result<(), DomainError> {
    let Some((path, step)) = reference.split_once('#') else {
        return Err(invalid_check("must include `#` and a job or step"));
    };
    validate_repo_path(path)?;
    if step.is_empty() {
        Err(invalid_check("must name a job or step after `#`"))
    } else {
        Ok(())
    }
}

fn validate_repo_path(path: &str) -> Result<(), DomainError> {
    if path.is_empty() {
        Err(invalid_check("must name a repo path"))
    } else {
        Ok(())
    }
}

fn is_hook_name(reference: &str) -> bool {
    HOOK_NAMES.contains(&reference)
}

fn path_before_hash(reference: &str) -> Option<&str> {
    nonempty(
        reference
            .split_once('#')
            .map_or(reference, |(path, _)| path),
    )
}

fn nonempty(value: &str) -> Option<&str> {
    if value.is_empty() { None } else { Some(value) }
}

fn invalid_check(reason: &'static str) -> DomainError {
    DomainError::Invalid {
        field: "enforced_by",
        reason,
    }
}
