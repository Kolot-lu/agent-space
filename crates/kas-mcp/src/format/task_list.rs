//! The task list's lines and the plain read of one task.

use super::summary::format_task_status;
use kas_domain::{Task, TaskId};
use std::collections::HashMap;
use std::fmt::Write as _;

/// For each task the shortest start of its id that no other task here shares.
pub(crate) fn short_task_ids(tasks: &[Task], min: usize) -> HashMap<TaskId, String> {
    let mut ids: Vec<(String, TaskId)> = tasks
        .iter()
        .map(|task| (task.id().to_string(), task.id()))
        .collect();
    ids.sort();
    let shared = |a: &str, b: &str| a.bytes().zip(b.bytes()).take_while(|(a, b)| a == b).count();
    ids.iter()
        .enumerate()
        .map(|(index, (text, id))| {
            let before = index.checked_sub(1).and_then(|at| ids.get(at));
            let longest = [before, ids.get(index + 1)]
                .into_iter()
                .flatten()
                .map(|(other, _)| shared(text, other))
                .max()
                .unwrap_or(0);
            let length = min.max(longest + 1);
            (*id, text.get(..length).unwrap_or(text).to_owned())
        })
        .collect()
}

/// One line of the task list.
pub(crate) fn format_task_line(task: &Task, id: &str, assignee: Option<&str>) -> String {
    format!(
        "{} id={id} status={} role={} assignee={}",
        task.title(),
        format_task_status(task.status()),
        task.role(),
        assignee.unwrap_or("-")
    )
}

/// What a task says about itself: no messages, diffs or hand-in summary.
pub(crate) fn format_task_card(task: &Task, assignee: Option<&str>, phase: Option<&str>) -> String {
    let assignee = match (task.assignee(), assignee) {
        (Some(id), Some(name)) => format!("{name} ({id})"),
        (Some(id), None) => id.to_string(),
        (None, _) => "-".into(),
    };
    let mut text = format!(
        "{}\nid={} status={} role={} assignee={assignee}",
        task.title(),
        task.id(),
        format_task_status(task.status()),
        task.role()
    );
    if let Some(phase) = phase {
        let _ = write!(text, " phase={phase}");
    }
    if let Some(reason) = task
        .cancellation()
        .and_then(|cancelled| cancelled.reason.as_deref())
    {
        let _ = write!(text, "\nCancelled: {reason}");
    }
    let spec = task.spec();
    if !spec.description.trim().is_empty() {
        let _ = write!(text, "\n\n{}", spec.description.trim_end());
    }
    for (heading, items) in [
        ("Steps", &spec.steps),
        ("Files", &spec.files),
        ("Acceptance", &spec.acceptance),
    ] {
        if !items.is_empty() {
            let _ = write!(text, "\n\n{heading}:\n- {}", items.join("\n- "));
        }
    }
    if let Some(decisions) = task.decisions_text() {
        let _ = write!(text, "\n\n{decisions}");
    }
    text
}
