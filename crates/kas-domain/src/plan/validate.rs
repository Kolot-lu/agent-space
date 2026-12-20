//! Shared field validation for plan nodes and phases.

use super::node::{PlanNodeKind, PlanPath, SourceRef};
use crate::{DomainError, MemoryRecordId};

const TITLE_MAX: usize = 120;
const NAME_MAX: usize = 80;
const DESCRIPTION_MAX: usize = 4000;
const GOAL_MAX: usize = 1000;
const STACK_MAX: usize = 12;
const STACK_ITEM_MAX: usize = 40;
const PATHS_MAX: usize = 50;
const DECISIONS_MAX: usize = 20;
const CRITERIA_MAX: usize = 20;
const CRITERION_MAX: usize = 300;

pub(super) fn check_parent_presence(
    kind: PlanNodeKind,
    has_parent: bool,
) -> Result<(), DomainError> {
    match (kind, has_parent) {
        (PlanNodeKind::Product, false) => Ok(()),
        (PlanNodeKind::Product, true) => Err(DomainError::Invalid {
            field: "parent",
            reason: "product must not have a parent",
        }),
        (_, false) => Err(DomainError::Invalid {
            field: "parent",
            reason: "only the product root may omit a parent",
        }),
        (_, true) => Ok(()),
    }
}

pub(super) fn normalize_title(title: &str) -> Result<String, DomainError> {
    normalize_label(title, TITLE_MAX, "title", "must be at most 120 characters")
}

pub(super) fn normalize_phase_name(name: &str) -> Result<String, DomainError> {
    normalize_label(name, NAME_MAX, "name", "must be at most 80 characters")
}

pub(super) fn validate_description(description: &str) -> Result<(), DomainError> {
    validate_max_chars(
        description,
        DESCRIPTION_MAX,
        "description",
        "must be at most 4000 characters",
    )
}

pub(super) fn validate_goal(goal: &str) -> Result<(), DomainError> {
    validate_max_chars(goal, GOAL_MAX, "goal", "must be at most 1000 characters")
}

pub(super) fn validate_stack(stack: Vec<String>) -> Result<Vec<String>, DomainError> {
    if stack.len() > STACK_MAX {
        return Err(DomainError::Invalid {
            field: "stack",
            reason: "must have at most 12 items",
        });
    }
    for item in &stack {
        let len = item.chars().count();
        if len == 0 || len > STACK_ITEM_MAX {
            return Err(DomainError::Invalid {
                field: "stack",
                reason: "each item must be 1..=40 characters",
            });
        }
    }
    Ok(stack)
}

pub(super) fn validate_paths(paths: Vec<PlanPath>) -> Result<Vec<PlanPath>, DomainError> {
    if paths.len() > PATHS_MAX {
        return Err(DomainError::Invalid {
            field: "paths",
            reason: "must have at most 50 paths",
        });
    }
    for path in &paths {
        validate_plan_path(&path.path)?;
    }
    Ok(paths)
}

pub(super) fn validate_decisions(decisions: &[MemoryRecordId]) -> Result<(), DomainError> {
    if decisions.len() > DECISIONS_MAX {
        Err(DomainError::Invalid {
            field: "decisions",
            reason: "must have at most 20 decisions",
        })
    } else {
        Ok(())
    }
}

pub(super) fn validate_source(source: &SourceRef) -> Result<(), DomainError> {
    if source.file.is_empty() {
        Err(DomainError::Invalid {
            field: "source",
            reason: "file must not be empty",
        })
    } else {
        Ok(())
    }
}

pub(super) fn validate_phase_number(number: u32) -> Result<(), DomainError> {
    if number == 0 {
        Err(DomainError::Invalid {
            field: "number",
            reason: "must be 1-based",
        })
    } else {
        Ok(())
    }
}

pub(super) fn validate_criteria(criteria: &[String]) -> Result<(), DomainError> {
    if criteria.len() > CRITERIA_MAX {
        return Err(DomainError::Invalid {
            field: "exit_criteria",
            reason: "must have at most 20 items",
        });
    }
    if criteria
        .iter()
        .any(|item| item.chars().count() > CRITERION_MAX)
    {
        return Err(DomainError::Invalid {
            field: "exit_criteria",
            reason: "each item must be at most 300 characters",
        });
    }
    Ok(())
}

fn normalize_label(
    value: &str,
    max: usize,
    field: &'static str,
    too_long: &'static str,
) -> Result<String, DomainError> {
    let value = value.trim().to_owned();
    match value.chars().count() {
        0 => Err(DomainError::Invalid {
            field,
            reason: "must not be empty",
        }),
        len if len > max => Err(DomainError::Invalid {
            field,
            reason: too_long,
        }),
        _ => Ok(value),
    }
}

fn validate_max_chars(
    value: &str,
    max: usize,
    field: &'static str,
    too_long: &'static str,
) -> Result<(), DomainError> {
    if value.chars().count() > max {
        Err(DomainError::Invalid {
            field,
            reason: too_long,
        })
    } else {
        Ok(())
    }
}

fn validate_plan_path(path: &str) -> Result<(), DomainError> {
    if path.is_empty() || path.starts_with('/') || path.contains('\\') {
        return Err(DomainError::Invalid {
            field: "path",
            reason: "must be a repo-relative path with `/` separators",
        });
    }
    if path
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(DomainError::Invalid {
            field: "path",
            reason: "must not contain empty, `.` or `..` components",
        });
    }
    Ok(())
}
