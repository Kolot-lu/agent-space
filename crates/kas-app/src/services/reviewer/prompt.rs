//! Builds the reviewer prompt from task, report, diff and rules.

use super::service::ReviewerService;
use crate::ports::FileChange;
use crate::services::review::ReviewTarget;
use crate::{CheckpointTarget, ProjectScope, TaskCheckpoints};
use kas_domain::{Task, TaskId};
use std::fmt::Write as _;

const DIFF_CAP: usize = 200_000;
const TEMPLATE: &str = include_str!("../../prompts/reviewer.md");

impl ReviewerService {
    pub(super) async fn review_prompt(&self, task: &Task) -> String {
        let mut body = String::from(TEMPLATE);
        body.push_str("\n## Task\n");
        body.push_str(task.title().as_str());
        body.push('\n');
        body.push_str(&spec_text(task));
        if task.text_changed_after_hand_in() {
            body.push_str(
                "\nThe task text changed after the hand-in: the work was made for the old text.\n",
            );
        }
        body.push_str("\n## Report\n");
        if let Some(summary) = task.summary() {
            body.push_str(summary);
            body.push('\n');
        } else {
            body.push_str("(no report)\n");
        }
        body.push_str("\n## Diff\n");
        body.push_str(&self.diff_text(task.id()).await);
        body.push_str("\n## Rules\n");
        body.push_str(&self.rules_text(task).await);
        body
    }

    async fn diff_text(&self, task: TaskId) -> String {
        let mut text = String::new();
        if let Some(review) = self.reviewer_bound_review()
            && let Ok(view) = review.get(ProjectScope::Owner, task).await
        {
            text.push_str(&format_target(&view.target));
            // Checkpoint diffs run against the live worktree, which may already hold the
            // agent's next task.
            if !view.task.hand_ins().is_empty() {
                if !view.may_include.is_empty() {
                    let _ = writeln!(
                        text,
                        "The diff may also contain work of these unapproved tasks: {}",
                        view.may_include.join(", ")
                    );
                }
                return cap_diff(text);
            }
        }
        if let Some(checkpoints) = self.checkpoints()
            && let Ok(list) = checkpoints.list(ProjectScope::Owner, task).await
            && let Some(number) = newest_checkpoint(&list)
            && let Ok(files) = checkpoints.diff(ProjectScope::Owner, task, number).await
        {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&format_files(&files));
        }
        cap_diff(text)
    }

    async fn rules_text(&self, task: &Task) -> String {
        let Some(rules) = self.rules() else {
            return "(no rules)\n".into();
        };
        let Ok(target) = rules.target_for_task(task).await else {
            return "(rules unavailable)\n".into();
        };
        match rules.for_target(task.project_id(), &target).await {
            Ok(views) if views.is_empty() => "(no rules)\n".into(),
            Ok(views) => {
                views
                    .iter()
                    .map(|view| format!("- {}: {}", view.record.title(), view.record.body()))
                    .collect::<Vec<_>>()
                    .join("\n")
                    + "\n"
            }
            Err(_) => "(rules unavailable)\n".into(),
        }
    }
}

fn spec_text(task: &Task) -> String {
    let spec = task.spec();
    let mut out = String::new();
    if !spec.description.is_empty() {
        out.push_str(&spec.description);
        out.push('\n');
    }
    for step in &spec.steps {
        out.push_str("- ");
        out.push_str(step);
        out.push('\n');
    }
    for item in &spec.acceptance {
        out.push_str("* ");
        out.push_str(item);
        out.push('\n');
    }
    if let Some(decisions) = task.decisions_text() {
        out.push_str(&decisions);
        out.push('\n');
    }
    out
}

fn format_target(target: &ReviewTarget) -> String {
    match target {
        ReviewTarget::NoAssignee => "no assignee\n".into(),
        ReviewTarget::InPlace => "in-place workspace\n".into(),
        ReviewTarget::Worktrees { repos } if repos.len() <= 1 => {
            let Some(repo) = repos.first() else {
                return "(no checkouts)\n".into();
            };
            let mut out = format!(
                "{} vs {} ({} commits ahead)\n",
                repo.review.branch, repo.review.target, repo.review.commits_ahead
            );
            out.push_str(&format_files(&repo.review.files));
            out
        }
        ReviewTarget::Worktrees { repos } => {
            let mut out = String::new();
            for repo in repos {
                let _ = write!(
                    out,
                    "## {}\n{} vs {} ({} commits ahead)\n",
                    repo.repo_name,
                    repo.review.branch,
                    repo.review.target,
                    repo.review.commits_ahead
                );
                out.push_str(&format_files(&repo.review.files));
            }
            out
        }
    }
}

fn format_files(files: &[FileChange]) -> String {
    if files.is_empty() {
        return "(no changes)\n".into();
    }
    files
        .iter()
        .map(|file| {
            if file.binary {
                format!("{} (binary)", file.path)
            } else {
                format!("{} +{} -{}", file.path, file.added, file.removed)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn newest_checkpoint(list: &TaskCheckpoints) -> Option<u32> {
    match &list.target {
        CheckpointTarget::Worktrees { repos } => repos
            .iter()
            .filter_map(|repo| repo.list.items.first().map(|item| item.number))
            .max(),
        CheckpointTarget::NoAssignee | CheckpointTarget::InPlace => None,
    }
}

fn cap_diff(text: String) -> String {
    if text.len() <= DIFF_CAP {
        return text;
    }
    let mut cut = DIFF_CAP;
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let mut out = text[..cut].to_owned();
    out.push_str("\ndiff truncated\n");
    out
}

#[cfg(test)]
mod spec_tests {
    #![allow(clippy::expect_used)]

    use super::spec_text;
    use kas_domain::{ProjectId, RoleName, Sender, Task, TaskId, TaskSpec, TaskTitle};

    #[test]
    fn the_reviewer_reads_the_decisions_after_the_description() {
        let mut task = Task::new(
            "00000000-0000-0000-0000-000000000001"
                .parse::<TaskId>()
                .expect("id"),
            "00000000-0000-0000-0000-000000000002"
                .parse::<ProjectId>()
                .expect("id"),
            TaskTitle::new("Login").expect("title"),
            TaskSpec {
                description: "Add a login page.".into(),
                ..TaskSpec::default()
            },
            RoleName::new("core").expect("role"),
        );
        task.add_decision(
            "Use passkeys.",
            Sender::User,
            time::OffsetDateTime::UNIX_EPOCH,
        )
        .expect("decision");

        let text = spec_text(&task);

        assert!(text.starts_with("Add a login page.\nDecisions"), "{text}");
        assert!(text.ends_with("1. Use passkeys.\n"), "{text}");
    }
}
