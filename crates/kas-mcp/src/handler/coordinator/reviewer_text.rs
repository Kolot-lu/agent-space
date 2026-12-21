//! Short text for coordinator `get_review`.

use kas_domain::{ReviewState, ReviewVerdict, TaskReviewRecord};

pub(super) fn format_review(record: &TaskReviewRecord) -> String {
    let mut out = format!("state: {}\n", record.state().name());
    if let ReviewState::Done { verdict } = record.state() {
        out.push_str("verdict: ");
        out.push_str(match verdict {
            ReviewVerdict::Approve => "approve",
            ReviewVerdict::RequestChanges => "request_changes",
        });
        out.push('\n');
    }
    if let Some(summary) = record.summary() {
        out.push_str("summary: ");
        out.push_str(summary);
        out.push('\n');
    }
    if record.findings().is_empty() {
        out.push_str("findings: none\n");
    } else {
        out.push_str("findings:\n");
        for finding in record.findings() {
            out.push_str("- ");
            out.push_str(match finding.severity() {
                kas_domain::FindingSeverity::Blocker => "blocker",
                kas_domain::FindingSeverity::Major => "major",
                kas_domain::FindingSeverity::Minor => "minor",
                kas_domain::FindingSeverity::Nit => "nit",
            });
            if let Some(file) = finding.file() {
                out.push(' ');
                out.push_str(file);
                if let Some(line) = finding.line() {
                    out.push(':');
                    out.push_str(&line.to_string());
                }
            }
            out.push_str(": ");
            out.push_str(finding.text());
            out.push('\n');
        }
    }
    out
}
