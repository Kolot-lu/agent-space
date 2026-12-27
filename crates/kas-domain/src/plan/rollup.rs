//! Derived plan status and progress. Nothing here is stored.

use super::node::PlanNode;
use crate::{PhaseId, PlanNodeId, ResumeStatus, TaskId, TaskStatus};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Derived status of a node or phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeStatus {
    /// No linked tasks.
    Empty,
    /// Every linked task is still todo.
    Todo,
    /// At least one task has left todo, and not every task is done.
    InProgress,
    /// A linked task is blocked, or a node mismatch is unaccepted.
    NeedsYou,
    /// Every linked task is done.
    Done,
}

/// Derived progress of a node, phase or the whole product.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// Derived status.
    pub status: NodeStatus,
    /// Weighted percent complete, `0..=100`. `100` only when every task is done.
    pub percent: u8,
    /// Distinct linked tasks.
    pub tasks_total: u32,
    /// Linked tasks in [`TaskStatus::Done`].
    pub tasks_done: u32,
    /// Sum of task weights.
    pub hours_total: f64,
    /// Sum of weight × task progress.
    pub hours_done: f64,
}

/// Task fields the roll-up needs. Callers pass [`crate::Estimate::hours`], or `6.0` when unset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskFacts {
    /// Task identifier.
    pub id: TaskId,
    /// Current task status.
    pub status: TaskStatus,
    /// Weight in hours.
    pub estimate_hours: f64,
    /// Plan nodes this task points at.
    pub nodes: Vec<PlanNodeId>,
    /// Phase this task belongs to.
    pub phase: Option<PhaseId>,
}

/// Progress of one task: Todo and cancelled 0, `InProgress` 0.5, Review 0.9, Done 1. Blocked uses `resume_to`.
#[must_use]
pub fn task_progress(status: &TaskStatus) -> f64 {
    match status {
        TaskStatus::Todo | TaskStatus::Cancelled => 0.0,
        TaskStatus::InProgress => 0.5,
        TaskStatus::Review => 0.9,
        TaskStatus::Done => 1.0,
        TaskStatus::Blocked { resume_to } => resume_progress(*resume_to),
    }
}

/// Rolls tasks up the node tree. A task counts once per node, including ancestor nodes.
#[must_use]
pub fn rollup_nodes(nodes: &[PlanNode], tasks: &[TaskFacts]) -> HashMap<PlanNodeId, Progress> {
    let by_id: HashMap<PlanNodeId, &PlanNode> =
        nodes.iter().map(|node| (node.id(), node)).collect();
    let children = children_map(nodes);
    let mut assigned: HashMap<PlanNodeId, HashSet<TaskId>> = HashMap::new();
    let task_by_id: HashMap<TaskId, &TaskFacts> =
        tasks.iter().map(|task| (task.id, task)).collect();

    for task in tasks {
        let mut seen_nodes = HashSet::new();
        for node_id in &task.nodes {
            if !by_id.contains_key(node_id) || !seen_nodes.insert(*node_id) {
                continue;
            }
            let mut current = Some(*node_id);
            let mut walked = HashSet::new();
            while let Some(id) = current {
                if !walked.insert(id) {
                    break;
                }
                assigned.entry(id).or_default().insert(task.id);
                current = by_id.get(&id).and_then(|node| node.parent());
            }
        }
    }

    let mut out = HashMap::with_capacity(nodes.len());
    for node in nodes {
        let ids = assigned.get(&node.id()).cloned().unwrap_or_default();
        let linked: Vec<&TaskFacts> = ids
            .iter()
            .filter_map(|id| task_by_id.get(id).copied())
            .collect();
        let needs_you = subtree_needs_check(node.id(), &by_id, &children);
        out.insert(node.id(), progress_of(&linked, needs_you));
    }
    out
}

/// Rolls up tasks that belong to `phase`.
#[must_use]
pub fn rollup_phase(phase: PhaseId, tasks: &[TaskFacts]) -> Progress {
    let linked: Vec<&TaskFacts> = tasks
        .iter()
        .filter(|task| task.phase == Some(phase))
        .collect();
    progress_of(&linked, false)
}

/// Rolls up every task, regardless of node or phase.
#[must_use]
pub fn rollup_all(tasks: &[TaskFacts]) -> Progress {
    let linked: Vec<&TaskFacts> = tasks.iter().collect();
    progress_of(&linked, false)
}

fn resume_progress(resume_to: ResumeStatus) -> f64 {
    match resume_to {
        ResumeStatus::Todo => 0.0,
        ResumeStatus::InProgress => 0.5,
        ResumeStatus::Review => 0.9,
    }
}

fn children_map(nodes: &[PlanNode]) -> HashMap<PlanNodeId, Vec<PlanNodeId>> {
    let mut children: HashMap<PlanNodeId, Vec<PlanNodeId>> = HashMap::new();
    for node in nodes {
        if let Some(parent) = node.parent() {
            children.entry(parent).or_default().push(node.id());
        }
    }
    for kids in children.values_mut() {
        kids.sort_unstable();
    }
    children
}

fn subtree_needs_check(
    root: PlanNodeId,
    by_id: &HashMap<PlanNodeId, &PlanNode>,
    children: &HashMap<PlanNodeId, Vec<PlanNodeId>>,
) -> bool {
    let mut stack = vec![root];
    let mut seen = HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if by_id.get(&id).is_some_and(|node| node.needs_check()) {
            return true;
        }
        if let Some(kids) = children.get(&id) {
            stack.extend(kids.iter().copied());
        }
    }
    false
}

fn progress_of(tasks: &[&TaskFacts], needs_check: bool) -> Progress {
    // A cancelled task is neither work to do nor work done.
    let tasks: Vec<&TaskFacts> = tasks
        .iter()
        .copied()
        .filter(|task| task.status != TaskStatus::Cancelled)
        .collect();
    let tasks_total = u32::try_from(tasks.len()).unwrap_or(u32::MAX);
    if tasks.is_empty() {
        return Progress {
            status: NodeStatus::Empty,
            percent: 0,
            tasks_total: 0,
            tasks_done: 0,
            hours_total: 0.0,
            hours_done: 0.0,
        };
    }

    let mut hours_total = 0.0;
    let mut hours_done = 0.0;
    let mut tasks_done = 0_u32;
    let mut any_blocked = false;
    let mut all_done = true;
    let mut any_not_todo = false;

    for task in &tasks {
        let weight = task.estimate_hours;
        let progress = task_progress(&task.status);
        hours_total += weight;
        hours_done += weight * progress;
        if matches!(task.status, TaskStatus::Done) {
            tasks_done = tasks_done.saturating_add(1);
        } else {
            all_done = false;
        }
        if matches!(task.status, TaskStatus::Blocked { .. }) {
            any_blocked = true;
        }
        if !matches!(task.status, TaskStatus::Todo) {
            any_not_todo = true;
        }
    }

    let status = if any_blocked || needs_check {
        NodeStatus::NeedsYou
    } else if all_done {
        NodeStatus::Done
    } else if any_not_todo {
        NodeStatus::InProgress
    } else {
        NodeStatus::Todo
    };

    Progress {
        status,
        percent: percent_of(hours_total, hours_done, all_done),
        tasks_total,
        tasks_done,
        hours_total,
        hours_done,
    }
}

fn percent_of(hours_total: f64, hours_done: f64, all_done: bool) -> u8 {
    if hours_total <= 0.0 {
        return u8::from(all_done) * 100;
    }
    let raw = (100.0 * hours_done / hours_total).round();
    let percent = if raw.is_finite() {
        percent_u8(raw.clamp(0.0, 100.0))
    } else {
        0
    };
    if all_done {
        100
    } else if percent == 100 {
        99
    } else {
        percent
    }
}

fn percent_u8(value: f64) -> u8 {
    if value <= 0.0 {
        0
    } else if value >= 100.0 {
        100
    } else {
        // `value` is already clamped to `(0, 100)`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            value as u8
        }
    }
}
