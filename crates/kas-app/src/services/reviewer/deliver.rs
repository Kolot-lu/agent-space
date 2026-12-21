//! Feed lines and coordinator handoff after a review is submitted.

use super::service::ReviewerService;
use crate::services::feed::append_feed_line;
use crate::{AppResult, ProjectScope};
use kas_domain::{
    AgentKind, FindingSeverity, MessageKind, Recipient, ReviewState, ReviewVerdict, Sender,
    TaskReviewRecord,
};

impl ReviewerService {
    pub(super) async fn post_done_feed(&self, record: &TaskReviewRecord) -> AppResult<()> {
        let verdict = verdict_label(record);
        let text = format!(
            "Reviewer {verdict}: {}",
            record.summary().unwrap_or("(no summary)")
        );
        append_feed_line(
            &self.deps,
            self.feed.as_ref(),
            record.project(),
            kas_domain::FeedKind::Status,
            None,
            &text,
            true,
        )
        .await?;
        Ok(())
    }

    pub(super) async fn deliver_findings(
        &self,
        record: &TaskReviewRecord,
        reviewer: kas_domain::AgentId,
    ) -> AppResult<()> {
        let Some(coordinator) = coordinator_id(self, record.project()).await? else {
            return Ok(());
        };
        self.mailbox
            .send(
                ProjectScope::Project(record.project()),
                record.project(),
                Sender::Agent { id: reviewer },
                Recipient::Agent { id: coordinator },
                MessageKind::Handoff,
                "task-review".into(),
                format_findings(record),
                None,
            )
            .await?;
        Ok(())
    }

    /// Coordinator wait line when the reviewer is enabled for `project`.
    pub async fn reviewer_wait_line(&self, project: kas_domain::ProjectId) -> Option<&'static str> {
        let snapshot = self.autonomy.get(project).await.ok()?;
        if snapshot.policy.reviewer().enabled() {
            Some(super::REVIEW_WAIT_LINE)
        } else {
            None
        }
    }
}

async fn coordinator_id(
    service: &ReviewerService,
    project: kas_domain::ProjectId,
) -> AppResult<Option<kas_domain::AgentId>> {
    let agents = service.deps.agents.list_by_project(project).await?;
    Ok(agents
        .into_iter()
        .find(|agent| agent.kind() == AgentKind::Coordinator)
        .map(|agent| agent.id()))
}

fn format_findings(record: &TaskReviewRecord) -> String {
    let mut body = format!(
        "Review of task {}: {}\n{}",
        record.task(),
        verdict_label(record),
        record.summary().unwrap_or("")
    );
    for finding in record.findings() {
        body.push_str("\n- ");
        body.push_str(severity_name(finding.severity()));
        if let Some(file) = finding.file() {
            body.push(' ');
            body.push_str(file);
            if let Some(line) = finding.line() {
                body.push(':');
                body.push_str(&line.to_string());
            }
        }
        body.push_str(": ");
        body.push_str(finding.text());
    }
    body
}

fn verdict_label(record: &TaskReviewRecord) -> &'static str {
    match record.state() {
        ReviewState::Done {
            verdict: ReviewVerdict::Approve,
        } => "approve",
        ReviewState::Done {
            verdict: ReviewVerdict::RequestChanges,
        } => "request_changes",
        other => other.name(),
    }
}

fn severity_name(severity: FindingSeverity) -> &'static str {
    match severity {
        FindingSeverity::Blocker => "blocker",
        FindingSeverity::Major => "major",
        FindingSeverity::Minor => "minor",
        FindingSeverity::Nit => "nit",
    }
}
