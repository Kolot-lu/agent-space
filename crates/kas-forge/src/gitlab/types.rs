//! GitLab REST v4 payloads (only the fields the port needs).

use crate::text::parse_time;
use kas_app::AppResult;
use kas_app::ports::{ForgeIssue, ForgePr, ForgeThread};
use kas_domain::PrState;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct User {
    pub(super) username: String,
}

#[derive(Deserialize)]
pub(super) struct TokenInfo {
    #[serde(default)]
    pub(super) scopes: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct Issue {
    iid: u64,
    title: String,
    description: Option<String>,
    #[serde(default)]
    labels: Vec<String>,
    state: String,
    web_url: String,
    updated_at: String,
}

impl Issue {
    pub(super) fn into_issue(self) -> AppResult<ForgeIssue> {
        Ok(ForgeIssue {
            number: self.iid,
            title: self.title,
            body: self.description.unwrap_or_default(),
            labels: self.labels,
            state: if self.state == "opened" {
                PrState::Open
            } else {
                PrState::Closed
            },
            url: self.web_url,
            updated_at: parse_time(&self.updated_at)?,
        })
    }
}

#[derive(Deserialize)]
pub(super) struct MergeRequest {
    iid: u64,
    web_url: String,
    state: String,
    sha: Option<String>,
    source_branch: String,
    detailed_merge_status: Option<String>,
    merge_commit_sha: Option<String>,
}

impl MergeRequest {
    pub(super) fn merge_sha(&self) -> Option<String> {
        self.merge_commit_sha.clone().or_else(|| self.sha.clone())
    }
}

impl From<MergeRequest> for ForgePr {
    fn from(mr: MergeRequest) -> Self {
        let state = match mr.state.as_str() {
            "merged" => PrState::Merged,
            "opened" => PrState::Open,
            _ => PrState::Closed,
        };
        let mergeable = match mr.detailed_merge_status.as_deref() {
            Some("mergeable") => Some(true),
            None | Some("checking" | "unchecked" | "preparing") => None,
            Some(_) => Some(false),
        };
        Self {
            number: mr.iid,
            url: mr.web_url,
            merged: state == PrState::Merged,
            state,
            head_sha: mr.sha.unwrap_or_default(),
            head_branch: mr.source_branch,
            mergeable,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Discussion {
    id: String,
    notes: Vec<Note>,
}

#[derive(Deserialize)]
struct Note {
    id: u64,
    body: String,
    author: Option<Author>,
    #[serde(default)]
    resolvable: bool,
    #[serde(default)]
    resolved: bool,
    position: Option<Position>,
}

#[derive(Deserialize)]
struct Author {
    username: String,
}

#[derive(Deserialize)]
struct Position {
    new_path: Option<String>,
    new_line: Option<u64>,
}

impl Discussion {
    /// Resolvable discussions only; plain comments and system notes are skipped.
    pub(super) fn into_thread(self, web_base: &str) -> Option<ForgeThread> {
        let first = self.notes.first()?;
        if !first.resolvable {
            return None;
        }
        let resolved = self
            .notes
            .iter()
            .filter(|note| note.resolvable)
            .all(|note| note.resolved);
        let position = first.position.as_ref();
        Some(ForgeThread {
            resolved,
            path: position.and_then(|pos| pos.new_path.clone()),
            line: position.and_then(|pos| pos.new_line),
            body: first.body.clone(),
            author: first
                .author
                .as_ref()
                .map_or_else(String::new, |author| author.username.clone()),
            url: format!("{web_base}#note_{}", first.id),
            id: self.id,
        })
    }
}

#[derive(Deserialize)]
pub(super) struct Pipeline {
    pub(super) id: u64,
    pub(super) status: String,
}

#[derive(Deserialize)]
pub(super) struct Job {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) status: String,
    pub(super) web_url: Option<String>,
    #[serde(default)]
    pub(super) allow_failure: bool,
}
