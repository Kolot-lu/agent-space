//! Reviewer policy and task-review records.

use kas_domain::{
    FindingSeverity, ReviewFinding, ReviewState, ReviewVerdict, ReviewerPolicy, TaskReviewRecord,
};
use kas_protocol::{
    self as wire, AgentId, FindingSeverityDto, ProjectId, ReviewFindingDto, ReviewStateDto,
    ReviewVerdictDto, ReviewerPolicyDto, TaskReviewRecordDto,
};

use super::agent::model_choice;
use super::time::unix_millis;

/// Maps a domain reviewer policy onto the wire DTO.
#[must_use]
pub(crate) fn reviewer_policy(policy: &ReviewerPolicy) -> ReviewerPolicyDto {
    ReviewerPolicyDto {
        enabled: policy.enabled(),
        choice: policy.choice().map(model_choice),
    }
}

/// Rebuilds a domain reviewer policy from the wire DTO.
///
/// # Errors
/// Returns a bad-request error when the model choice is invalid.
pub(crate) fn reviewer_policy_in(
    policy: &ReviewerPolicyDto,
) -> Result<ReviewerPolicy, kas_protocol::ApiError> {
    let choice = match &policy.choice {
        Some(choice) => Some(super::agent::model_choice_in(choice)?),
        None => None,
    };
    Ok(ReviewerPolicy::new(policy.enabled, choice))
}

/// Maps a stored review record onto the wire DTO.
#[must_use]
pub(crate) fn task_review_record(record: &TaskReviewRecord) -> TaskReviewRecordDto {
    TaskReviewRecordDto {
        id: wire::ReviewId::new(record.id().to_string()),
        project: ProjectId::new(record.project().to_string()),
        task: wire::TaskId::new(record.task().to_string()),
        author: AgentId::new(record.author().to_string()),
        state: review_state(record.state()),
        summary: record.summary().map(str::to_owned),
        findings: record.findings().iter().map(finding).collect(),
        requested_at: unix_millis(record.requested_at()),
        finished_at: record.finished_at().map(unix_millis),
    }
}

fn review_state(state: &ReviewState) -> ReviewStateDto {
    match state {
        ReviewState::Pending => ReviewStateDto::Pending,
        ReviewState::Running { reviewer } => ReviewStateDto::Running {
            reviewer: AgentId::new(reviewer.to_string()),
        },
        ReviewState::Done { verdict } => ReviewStateDto::Done {
            verdict: review_verdict(*verdict),
        },
        ReviewState::Cancelled => ReviewStateDto::Cancelled,
    }
}

fn review_verdict(verdict: ReviewVerdict) -> ReviewVerdictDto {
    match verdict {
        ReviewVerdict::Approve => ReviewVerdictDto::Approve,
        ReviewVerdict::RequestChanges => ReviewVerdictDto::RequestChanges,
    }
}

fn finding(finding: &ReviewFinding) -> ReviewFindingDto {
    ReviewFindingDto {
        severity: severity(finding.severity()),
        file: finding.file().map(str::to_owned),
        line: finding.line(),
        text: finding.text().to_owned(),
    }
}

fn severity(severity: FindingSeverity) -> FindingSeverityDto {
    match severity {
        FindingSeverity::Blocker => FindingSeverityDto::Blocker,
        FindingSeverity::Major => FindingSeverityDto::Major,
        FindingSeverity::Minor => FindingSeverityDto::Minor,
        FindingSeverity::Nit => FindingSeverityDto::Nit,
    }
}
