//! Canned data for [`FakeForge`](super::FakeForge).

use crate::ports::{ForgeCheck, ForgeCheckRef, ForgeCi, ForgeIssue, ForgePr, ForgeThread};
use kas_domain::{CiState, PrState};
use time::OffsetDateTime;

pub(super) fn sample_issue(number: u64, title: &str) -> ForgeIssue {
    ForgeIssue {
        number,
        title: title.into(),
        body: "body".into(),
        labels: vec!["kas".into()],
        state: PrState::Open,
        url: format!("https://forge.example/acme/widget/issues/{number}"),
        updated_at: OffsetDateTime::UNIX_EPOCH,
    }
}

pub(super) fn sample_pr(number: u64, sha: &str, merged: bool) -> ForgePr {
    ForgePr {
        number,
        url: format!("https://forge.example/acme/widget/pull/{number}"),
        state: if merged {
            PrState::Merged
        } else {
            PrState::Open
        },
        head_sha: sha.into(),
        head_branch: "kas/task".into(),
        mergeable: Some(true),
        merged,
    }
}

/// An open or resolved review thread on `src/lib.rs:4`.
#[must_use]
pub fn sample_thread(id: &str, resolved: bool, body: &str) -> ForgeThread {
    ForgeThread {
        id: id.into(),
        resolved,
        path: Some("src/lib.rs".into()),
        line: Some(4),
        body: body.into(),
        author: "octo-user".into(),
        url: format!("https://forge.example/thread/{id}"),
    }
}

/// A failing `unit` check with a log reference `job-1`.
#[must_use]
pub fn sample_ci() -> ForgeCi {
    ForgeCi {
        state: CiState::Failure {
            checks: vec!["unit".into()],
        },
        checks: vec![ForgeCheck {
            name: "unit".into(),
            url: Some("https://forge.example/checks/1".into()),
            log_ref: ForgeCheckRef { id: "job-1".into() },
        }],
    }
}

pub(super) fn cap_tail(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let start = text.len().saturating_sub(max_bytes);
    text.get(start..).unwrap_or(text).to_owned()
}
