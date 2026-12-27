//! Which of an agent's tasks it is working on.

use super::{Task, TaskStatus};
use crate::AgentId;

/// The open task `agent` is working on: the one in progress, else a todo one, else the one in
/// review, else a blocked one; the newest within each. Done tasks are never picked.
#[must_use]
pub fn current_task(tasks: &[Task], agent: AgentId) -> Option<&Task> {
    tasks
        .iter()
        .filter(|task| task.assignee() == Some(agent))
        .filter_map(|task| rank(task.status()).map(|rank| (rank, task)))
        .min_by(|(left_rank, left), (right_rank, right)| {
            left_rank
                .cmp(right_rank)
                .then_with(|| right.id().cmp(&left.id()))
        })
        .map(|(_, task)| task)
}

/// The tasks `agent` could equally mean when it names none: two or more in progress, or two or
/// more todo with none started (the newest was not necessarily handed over first). Empty when
/// there is no such doubt; anything that changes a task must then ask for its id.
#[must_use]
pub fn ambiguous_tasks(tasks: &[Task], agent: AgentId) -> Vec<&Task> {
    let with = |status: TaskStatus| -> Vec<&Task> {
        tasks
            .iter()
            .filter(|task| task.assignee() == Some(agent) && *task.status() == status)
            .collect()
    };
    let started = with(TaskStatus::InProgress);
    let candidates = if started.is_empty() {
        with(TaskStatus::Todo)
    } else {
        started
    };
    if candidates.len() < 2 {
        return Vec::new();
    }
    candidates
}

fn rank(status: &TaskStatus) -> Option<u8> {
    match status {
        TaskStatus::InProgress => Some(0),
        TaskStatus::Todo => Some(1),
        TaskStatus::Review => Some(2),
        TaskStatus::Blocked { .. } => Some(3),
        TaskStatus::Done | TaskStatus::Cancelled => None,
    }
}
