//! GitHub REST / GraphQL payloads (only the fields the port needs).

use crate::text::parse_time;
use kas_app::AppResult;
use kas_app::ports::{ForgeIssue, ForgePr};
use kas_domain::PrState;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct User {
    pub(super) login: String,
}

#[derive(Deserialize)]
pub(super) struct Label {
    name: String,
}

#[derive(Deserialize)]
pub(super) struct Issue {
    number: u64,
    title: String,
    body: Option<String>,
    #[serde(default)]
    labels: Vec<Label>,
    state: String,
    html_url: String,
    updated_at: String,
    pull_request: Option<serde_json::Value>,
}

impl Issue {
    /// `None` for pull requests, which the issues endpoint also lists.
    pub(super) fn into_issue(self) -> AppResult<Option<ForgeIssue>> {
        if self.pull_request.is_some() {
            return Ok(None);
        }
        Ok(Some(ForgeIssue {
            number: self.number,
            title: self.title,
            body: self.body.unwrap_or_default(),
            labels: self.labels.into_iter().map(|label| label.name).collect(),
            state: if self.state == "open" {
                PrState::Open
            } else {
                PrState::Closed
            },
            url: self.html_url,
            updated_at: parse_time(&self.updated_at)?,
        }))
    }
}

#[derive(Deserialize)]
struct Head {
    sha: String,
    #[serde(rename = "ref")]
    branch: String,
}

#[derive(Deserialize)]
pub(super) struct Pull {
    number: u64,
    html_url: String,
    state: String,
    #[serde(default)]
    merged: bool,
    mergeable: Option<bool>,
    head: Head,
}

impl From<Pull> for ForgePr {
    fn from(pull: Pull) -> Self {
        let state = if pull.merged {
            PrState::Merged
        } else if pull.state == "open" {
            PrState::Open
        } else {
            PrState::Closed
        };
        Self {
            number: pull.number,
            url: pull.html_url,
            state,
            head_sha: pull.head.sha,
            head_branch: pull.head.branch,
            mergeable: pull.mergeable,
            merged: pull.merged,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct MergeBody {
    pub(super) sha: Option<String>,
    pub(super) message: Option<String>,
}
