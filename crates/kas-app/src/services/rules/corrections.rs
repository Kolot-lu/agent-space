//! Propose a project rule when the same review comment repeats across tasks.

use super::RulesService;
use super::types::RuleInput;
use crate::AppResult;
use crate::services::lookup::{load_project, not_found};
use crate::services::review::parse_send_back_body;
use kas_domain::{
    CORRECTION_SIMILARITY, ProjectId, RuleIssueKind, RuleScope, RuleSource, Sender, TaskId,
    make_title, rule_similarity,
};

/// Newest project messages scanned for earlier send-back notes.
const CORRECTION_SCAN: usize = 500;
/// Titles listed on a correction proposal, including the current task.
const SEEN_TITLE_CAP: usize = 5;
const CHANGES_REQUESTED: &str = "changes requested";

impl RulesService {
    /// Records a review comment and proposes a rule when a similar comment already appeared
    /// on another task.
    ///
    /// Returns `Ok(Some(view))` when a new proposal was stored. Failures never change task
    /// status; [`crate::ReviewService::send_back`] logs them.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the project or task is missing, or port
    /// failures from messages, rules or [`Self::propose`].
    pub async fn note_correction(
        &self,
        project: ProjectId,
        task: TaskId,
        comment: &str,
    ) -> AppResult<Option<super::types::RuleView>> {
        load_project(&self.deps, project).await?;
        let task = not_found("task", task.to_string(), self.deps.tasks.get(task).await?)?;
        if task.project_id() != project {
            return Err(crate::AppError::NotFound {
                entity: "task",
                id: task.id().to_string(),
            });
        }
        let comment = comment.trim();
        if comment.is_empty() {
            return Ok(None);
        }
        let current_title = task.title().as_str();
        let similar = self
            .similar_earlier(project, current_title, comment)
            .await?;
        if similar.is_empty() {
            return Ok(None);
        }
        self.propose_from_corrections(project, current_title, comment, &similar)
            .await
    }

    async fn similar_earlier(
        &self,
        project: ProjectId,
        current_title: &str,
        comment: &str,
    ) -> AppResult<Vec<String>> {
        let messages = self
            .deps
            .messages
            .list_by_project(project, CORRECTION_SCAN)
            .await?;
        let mut titles = Vec::new();
        for message in messages {
            if message.from() != &Sender::User || message.subject() != CHANGES_REQUESTED {
                continue;
            }
            let Some((title, earlier)) = parse_send_back_body(message.body()) else {
                continue;
            };
            if title == current_title {
                continue;
            }
            if comments_similar(comment, &earlier) {
                titles.push(title);
            }
        }
        Ok(titles)
    }

    async fn propose_from_corrections(
        &self,
        project: ProjectId,
        current_title: &str,
        comment: &str,
        earlier_titles: &[String],
    ) -> AppResult<Option<super::types::RuleView>> {
        let title = make_title(comment);
        if title.is_empty() {
            return Ok(None);
        }
        let times = earlier_titles.len() + 1;
        let reason = format!("Same review comment {times} times");
        let draft = RuleInput {
            title: title.clone(),
            body: comment.to_owned(),
            scope: RuleScope::Project,
            tags: Vec::new(),
            reason: Some(reason.clone()),
        };
        if self.has_duplicate(project, &draft).await? {
            return Ok(None);
        }
        let body = format!(
            "{comment}\n\nSeen in reviews of: {}",
            seen_in_reviews(current_title, earlier_titles)
        );
        let view = self
            .propose(
                project,
                Sender::System,
                RuleSource::Correction,
                RuleInput {
                    title,
                    body,
                    scope: RuleScope::Project,
                    tags: Vec::new(),
                    reason: Some(reason),
                },
            )
            .await?;
        Ok(Some(view))
    }

    async fn has_duplicate(&self, project: ProjectId, input: &RuleInput) -> AppResult<bool> {
        Ok(self
            .check(project, input, None)
            .await?
            .iter()
            .any(|issue| issue.kind == RuleIssueKind::Duplicate))
    }
}

fn comments_similar(left: &str, right: &str) -> bool {
    rule_similarity(left, right) >= CORRECTION_SIMILARITY
}

fn seen_in_reviews(current: &str, earlier: &[String]) -> String {
    let mut titles = Vec::new();
    push_distinct(&mut titles, current);
    for title in earlier {
        if titles.len() == SEEN_TITLE_CAP {
            break;
        }
        push_distinct(&mut titles, title);
    }
    titles
        .iter()
        .map(|title| format!("\"{title}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

fn push_distinct(titles: &mut Vec<String>, title: &str) {
    if titles.len() < SEEN_TITLE_CAP && !titles.iter().any(|seen| seen == title) {
        titles.push(title.to_owned());
    }
}
