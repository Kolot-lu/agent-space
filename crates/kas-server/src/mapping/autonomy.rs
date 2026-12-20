//! Autonomy snapshot DTOs.

use kas_app::AutonomySnapshot;
use kas_domain::{self as domain};
use kas_protocol::{
    self as wire, ApiError, AutonomyMode, AutonomyPolicy, AutonomyState, AutonomyStopReason,
    Budget, ErrorCode,
};

use super::time::unix_millis;

/// Maps a service snapshot onto the wire payload fields.
#[must_use]
pub(crate) fn autonomy(snapshot: &AutonomySnapshot) -> (AutonomyPolicy, AutonomyState, u64, u32) {
    (
        policy(&snapshot.policy),
        state(&snapshot.state),
        snapshot.tokens_used,
        snapshot.minutes_used,
    )
}

/// Rebuilds a domain policy from a wire policy.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the failure limit is out of range.
pub(crate) fn policy_in(policy: &AutonomyPolicy) -> Result<domain::AutonomyPolicy, ApiError> {
    domain::AutonomyPolicy::new(
        mode_in(policy.mode),
        policy.max_consecutive_failures,
        domain::Budget {
            max_tokens: policy.budget.max_tokens,
            max_minutes: policy.budget.max_minutes,
        },
    )
    .map_err(|err| ApiError {
        code: ErrorCode::BadRequest,
        message: err.to_string(),
    })
}

fn policy(policy: &domain::AutonomyPolicy) -> AutonomyPolicy {
    AutonomyPolicy {
        mode: mode(policy.mode()),
        max_consecutive_failures: policy.max_consecutive_failures(),
        budget: Budget {
            max_tokens: policy.budget().max_tokens,
            max_minutes: policy.budget().max_minutes,
        },
    }
}

fn mode(mode: domain::AutonomyMode) -> AutonomyMode {
    match mode {
        domain::AutonomyMode::Manual => AutonomyMode::Manual,
        domain::AutonomyMode::Semi => AutonomyMode::Semi,
        domain::AutonomyMode::Auto => AutonomyMode::Auto,
    }
}

fn mode_in(mode: AutonomyMode) -> domain::AutonomyMode {
    match mode {
        AutonomyMode::Manual => domain::AutonomyMode::Manual,
        AutonomyMode::Semi => domain::AutonomyMode::Semi,
        AutonomyMode::Auto => domain::AutonomyMode::Auto,
    }
}

fn state(state: &domain::AutonomyState) -> AutonomyState {
    match state {
        domain::AutonomyState::Running { since } => AutonomyState::Running {
            since: unix_millis(*since),
        },
        domain::AutonomyState::Stopped { reason, at } => AutonomyState::Stopped {
            reason: stop_reason(reason),
            at: unix_millis(*at),
        },
    }
}

fn stop_reason(reason: &domain::AutonomyStopReason) -> AutonomyStopReason {
    match reason {
        domain::AutonomyStopReason::BudgetTokens { used, limit } => {
            AutonomyStopReason::BudgetTokens {
                used: *used,
                limit: *limit,
            }
        }
        domain::AutonomyStopReason::BudgetTime { minutes } => {
            AutonomyStopReason::BudgetTime { minutes: *minutes }
        }
        domain::AutonomyStopReason::RepeatedFailures { task, count } => {
            AutonomyStopReason::RepeatedFailures {
                task: wire::TaskId::new(task.to_string()),
                count: *count,
            }
        }
        domain::AutonomyStopReason::UnanswerablePermission { request } => {
            AutonomyStopReason::UnanswerablePermission {
                request: wire::PermissionRequestId::new(request.to_string()),
            }
        }
        domain::AutonomyStopReason::PhaseFinished { phase } => AutonomyStopReason::PhaseFinished {
            phase: wire::PhaseId::new(phase.to_string()),
        },
        domain::AutonomyStopReason::PlanFinished => AutonomyStopReason::PlanFinished,
        domain::AutonomyStopReason::UserPaused => AutonomyStopReason::UserPaused,
    }
}
