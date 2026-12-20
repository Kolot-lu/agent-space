//! Work report and feed-entry DTOs.

use kas_domain::{self as domain};
use kas_protocol::{self as wire, FeedEntryDto, FeedKind, ReportDto, ReportOutcome};

use super::time::unix_millis;

/// Maps a domain report to the wire DTO.
#[must_use]
pub(crate) fn report(report: &domain::Report) -> ReportDto {
    ReportDto {
        id: wire::ReportId::new(report.id().to_string()),
        project: wire::ProjectId::new(report.project().to_string()),
        agent: wire::AgentId::new(report.agent().to_string()),
        task: report.task().map(|id| wire::TaskId::new(id.to_string())),
        outcome: report_outcome(report.outcome()),
        summary: report.summary().to_owned(),
        files_changed: report.files_changed().to_vec(),
        learnings: report.learnings().to_vec(),
        blockers: report.blockers().map(str::to_owned),
        created_at: unix_millis(report.created_at()),
    }
}

/// Maps a domain feed entry to the wire DTO.
#[must_use]
pub(crate) fn feed_entry(entry: &domain::FeedEntry) -> FeedEntryDto {
    FeedEntryDto {
        id: wire::FeedEntryId::new(entry.id().to_string()),
        project: wire::ProjectId::new(entry.project().to_string()),
        at: unix_millis(entry.at()),
        kind: feed_kind(entry.kind()),
        author: entry.author().map(|id| wire::AgentId::new(id.to_string())),
        text: entry.text().to_owned(),
    }
}

fn report_outcome(outcome: domain::ReportOutcome) -> ReportOutcome {
    match outcome {
        domain::ReportOutcome::Completed => ReportOutcome::Completed,
        domain::ReportOutcome::Blocked => ReportOutcome::Blocked,
        domain::ReportOutcome::Failed => ReportOutcome::Failed,
        domain::ReportOutcome::Crashed => ReportOutcome::Crashed,
    }
}

fn feed_kind(kind: &domain::FeedKind) -> FeedKind {
    match kind {
        domain::FeedKind::Report { report } => FeedKind::Report {
            report: wire::ReportId::new(report.to_string()),
        },
        domain::FeedKind::Status => FeedKind::Status,
        domain::FeedKind::Autonomy => FeedKind::Autonomy,
        domain::FeedKind::Question { question } => FeedKind::Question {
            question: wire::QuestionId::new(question.to_string()),
        },
    }
}
