//! MCP text for review, approve and checkpoint outcomes.

use super::review_queued::format_queued;
use kas_app::{
    ApproveOutcome, CheckpointTarget, OpenedPr, RepoFiles, RepoMerge, RepoReview, ReviewTarget,
    RollbackOutcome, TaskCheckpoints, TaskReview,
};

pub(super) fn format_approve_outcome(outcome: &ApproveOutcome) -> String {
    match outcome {
        ApproveOutcome::Done { merges } => format_done_merges(merges),
        ApproveOutcome::Conflicts { repos } => format_refusal_repos("conflicts", repos),
        ApproveOutcome::TargetDirty { repos } => format_dirty_repos(repos),
        ApproveOutcome::Partial {
            merged,
            stopped,
            reason,
        } => {
            let merged_names = merged
                .iter()
                .map(|item| item.repo_name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "partial: merged [{merged_names}]; stopped in {} ({reason}): {}",
                stopped.repo_name,
                stopped.files.join(", ")
            )
        }
        ApproveOutcome::PullRequests { prs, merged } => format_pull_requests(prs, merged),
        ApproveOutcome::Queued { repos } => format_queued(repos),
    }
}

fn format_pull_requests(prs: &[OpenedPr], merged: &[RepoMerge]) -> String {
    let opened: Vec<String> = prs
        .iter()
        .map(|pr| format!("opened PR {} #{} {}", pr.repo_name, pr.number, pr.url))
        .collect();
    let text = opened.join(", ");
    if merged.is_empty() {
        text
    } else {
        format!("{text}; {}", format_done_merges(merged))
    }
}

pub(super) fn format_done_merges(merges: &[RepoMerge]) -> String {
    match merges {
        [] => "approved".into(),
        [only] => {
            let done = only.commit.as_deref().map_or_else(
                || "approved".into(),
                |commit| format!("approved and merged ({})", short(commit)),
            );
            match &only.note {
                Some(note) => format!("{done}: {note}"),
                None => done,
            }
        }
        many => {
            let parts: Vec<String> = many.iter().map(format_repo_merge).collect();
            let how = if many.iter().any(|item| item.commit.is_some()) {
                "approved and merged"
            } else {
                "approved"
            };
            format!("{how}: {}", parts.join(", "))
        }
    }
}

fn format_repo_merge(item: &RepoMerge) -> String {
    let merged = item.commit.as_deref().map(short);
    let detail = match (merged, &item.note) {
        (Some(commit), Some(note)) => format!("{commit}, {note}"),
        (Some(commit), None) => commit,
        (None, Some(note)) => note.clone(),
        (None, None) => "nothing to merge".into(),
    };
    format!("{} ({detail})", item.repo_name)
}

fn short(commit: &str) -> String {
    commit.chars().take(7).collect()
}

fn format_refusal_repos(kind: &str, repos: &[RepoFiles]) -> String {
    if let [only] = repos {
        return format!(
            "{kind} in {} file(s): {}",
            only.files.len(),
            only.files.join(", ")
        );
    }
    let parts: Vec<String> = repos
        .iter()
        .map(|repo| {
            format!(
                "{}: {}",
                repo.repo_name,
                if repo.files.is_empty() {
                    "(none)".into()
                } else {
                    repo.files.join(", ")
                }
            )
        })
        .collect();
    format!("{kind} in {}: {}", repos.len(), parts.join("; "))
}

fn format_dirty_repos(repos: &[RepoFiles]) -> String {
    if let [only] = repos {
        return format!(
            "target branch dirty ({} path(s)): {}",
            only.files.len(),
            only.files.join(", ")
        );
    }
    let parts: Vec<String> = repos
        .iter()
        .map(|repo| format!("{}: {}", repo.repo_name, repo.files.join(", ")))
        .collect();
    format!(
        "target branch dirty in {}: {}",
        repos.len(),
        parts.join("; ")
    )
}

pub(super) fn format_task_checkpoints(checkpoints: &TaskCheckpoints) -> String {
    match &checkpoints.target {
        CheckpointTarget::NoAssignee => {
            "checkpoints need an agent working in its own worktree (no assignee)".into()
        }
        CheckpointTarget::InPlace => {
            "checkpoints need an agent working in its own worktree (in-place agent)".into()
        }
        CheckpointTarget::Worktrees { repos } if repos.iter().all(|r| r.list.items.is_empty()) => {
            "No checkpoints yet. One is saved when work starts, when the task is sent for review and when it is sent back.".into()
        }
        CheckpointTarget::Worktrees { repos } if repos.len() == 1 => {
            format_checkpoint_list(&repos[0].list)
        }
        CheckpointTarget::Worktrees { repos } => repos
            .iter()
            .map(|repo| {
                format!(
                    "## {}\n{}",
                    repo.repo_name,
                    format_checkpoint_list(&repo.list)
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
    }
}

fn format_checkpoint_list(list: &kas_app::CheckpointList) -> String {
    let current = list.current;
    list.items
        .iter()
        .map(|item| {
            let marker = if current == Some(item.number) {
                " (current)"
            } else {
                ""
            };
            format!(
                "#{} {} · {} · {} files +{} −{}{marker}",
                item.number, item.label, item.created_at, item.files, item.added, item.removed
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn format_rollback_outcome(outcome: &RollbackOutcome) -> String {
    let paused = if outcome.paused_agent {
        "agent paused"
    } else {
        "agent not paused"
    };
    let mut text = format!(
        "rolled back; backup “{}” (#{}); {paused}",
        outcome.backup.label, outcome.backup.number
    );
    if !outcome.untouched.is_empty() {
        text.push_str("; untouched: ");
        text.push_str(&outcome.untouched.join(", "));
    }
    text
}

/// Said wherever handed-in work is looked at.
pub(super) const TEXT_CHANGED: &str = "The task text changed after the hand-in.";

pub(super) fn format_task_review(review: &TaskReview) -> String {
    let mut text = format_review_target(review);
    if !review.may_include.is_empty() {
        text.push_str("\nThe diff may also contain work of these unapproved tasks: ");
        text.push_str(&review.may_include.join(", "));
    }
    if review.task.text_changed_after_hand_in() {
        text.push('\n');
        text.push_str(TEXT_CHANGED);
    }
    if let Some(decisions) = review.task.decisions_text() {
        text.push('\n');
        text.push_str(&decisions);
    }
    text
}

fn format_review_target(review: &TaskReview) -> String {
    match &review.target {
        ReviewTarget::NoAssignee => format!(
            "{}: no assignee (approve marks done only)",
            review.task.title()
        ),
        ReviewTarget::InPlace => format!(
            "{}: no writable checkout (approve marks done only)",
            review.task.title()
        ),
        ReviewTarget::Worktrees { repos } if repos.len() == 1 => {
            format_one_repo_review(review.task.title().as_str(), &repos[0])
        }
        ReviewTarget::Worktrees { repos } => {
            let mut blocks: Vec<String> = repos.iter().map(format_repo_review_block).collect();
            let total_files: usize = repos.iter().map(|r| r.review.files.len()).sum();
            let total_conflicts: usize = repos.iter().map(|r| r.review.conflicts.len()).sum();
            blocks.push(format!(
                "total: {} repo(s), {total_files} files, {total_conflicts} conflict path(s)",
                repos.len()
            ));
            format!("{}:\n{}", review.task.title(), blocks.join("\n"))
        }
    }
}

fn format_one_repo_review(title: &str, repo: &RepoReview) -> String {
    let stats = review_file_stats(repo);
    format!(
        "{title}: {} → {} ({}), {} files +{} −{}, {} uncommitted, {}",
        repo.review.branch,
        repo.review.target,
        repo.repo_name,
        repo.review.files.len(),
        stats.added,
        stats.removed,
        repo.review.uncommitted_files,
        stats.conflicts
    )
}

fn format_repo_review_block(repo: &RepoReview) -> String {
    let stats = review_file_stats(repo);
    format!(
        "## {}: {} → {}, ahead {}, {} files +{} −{}, {} uncommitted, {}",
        repo.repo_name,
        repo.review.branch,
        repo.review.target,
        repo.review.commits_ahead,
        repo.review.files.len(),
        stats.added,
        stats.removed,
        repo.review.uncommitted_files,
        stats.conflicts
    )
}

struct ReviewFileStats {
    added: u32,
    removed: u32,
    conflicts: String,
}

fn review_file_stats(repo: &RepoReview) -> ReviewFileStats {
    let (added, removed) = repo.review.files.iter().fold((0u32, 0u32), |acc, file| {
        (
            acc.0.saturating_add(file.added),
            acc.1.saturating_add(file.removed),
        )
    });
    let conflicts = if repo.review.conflicts.is_empty() {
        "no conflicts".to_owned()
    } else {
        format!("conflicts in {}", repo.review.conflicts.join(", "))
    };
    ReviewFileStats {
        added,
        removed,
        conflicts,
    }
}

pub(super) fn format_checkpoint_diff(files: &[kas_app::FileChange]) -> String {
    if files.is_empty() {
        return "(no changes)".into();
    }
    files
        .iter()
        .map(|f| {
            if f.binary {
                format!("{} (binary)", f.path)
            } else {
                format!("{} +{} −{}", f.path, f.added, f.removed)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
