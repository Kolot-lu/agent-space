//! Classification helpers for role filters and autonomy changes.

use super::ChangeClass;
use crate::{AutonomyMode, AutonomyPolicy, RoleFilter, RoleName};

pub(super) fn roles_class(from: &RoleFilter, roles: &RoleFilter) -> ChangeClass {
    if roles.is_subset_of(from) {
        ChangeClass::Safe
    } else {
        ChangeClass::Sensitive
    }
}

pub(super) fn repo_roles_class(from: &[RoleName], roles: &[RoleName]) -> ChangeClass {
    if roles.is_empty() {
        return ChangeClass::Safe;
    }
    if from.is_empty() {
        return ChangeClass::Sensitive;
    }
    roles_class(
        &RoleFilter::Roles(from.to_vec()),
        &RoleFilter::Roles(roles.to_vec()),
    )
}

pub(super) fn raises_autonomy(current: &AutonomyPolicy, next: &AutonomyPolicy) -> bool {
    mode_rank(next.mode()) > mode_rank(current.mode())
        || cap_raised(current.budget().max_tokens, next.budget().max_tokens)
        || cap_raised(current.budget().max_minutes, next.budget().max_minutes)
        || next.max_consecutive_failures() > current.max_consecutive_failures()
}

fn mode_rank(mode: AutonomyMode) -> u8 {
    match mode {
        AutonomyMode::Manual => 0,
        AutonomyMode::Semi => 1,
        AutonomyMode::Auto => 2,
    }
}

/// `None` means unlimited, so `Some → None` is a raise and `None → Some` is a lower.
fn cap_raised<T: PartialOrd>(current: Option<T>, next: Option<T>) -> bool {
    match (current, next) {
        (Some(_), None) => true,
        (Some(old), Some(new)) => new > old,
        (None, _) => false,
    }
}
