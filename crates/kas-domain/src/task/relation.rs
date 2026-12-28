//! Links between tasks. They are information: none of them stops an agent from starting.

use super::Task;
use crate::{DomainError, TaskId};
use serde::{Deserialize, Serialize};

/// Links of one kind a task may hold.
const LINKS_MAX: usize = 20;

/// How one task relates to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskLinkKind {
    /// The task needs the other one first; kept in [`Task::depends_on`].
    Needs,
    /// The two belong together. Stored on one of them, true for both.
    With,
    /// The task follows up on the other one.
    FollowUpOf,
}

/// A stored link to another task; [`TaskLinkKind::Needs`] is never one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskLink {
    /// How they relate.
    pub kind: TaskLinkKind,
    /// The other task.
    pub task: TaskId,
}

impl Task {
    /// Stored links, oldest first.
    #[must_use]
    pub fn links(&self) -> &[TaskLink] {
        &self.links
    }

    /// The tasks linked together with this one, from either side.
    #[must_use]
    pub fn linked_with(&self, tasks: &[Task]) -> Vec<TaskId> {
        let mine = self.targets(TaskLinkKind::With);
        let theirs = tasks
            .iter()
            .filter(|other| other.targets(TaskLinkKind::With).contains(&self.id))
            .map(|other| other.id);
        let mut both: Vec<TaskId> = mine.into_iter().chain(theirs).collect();
        both.sort_by_key(ToString::to_string);
        both.dedup();
        both
    }

    /// The tasks this one links to with `kind`.
    #[must_use]
    pub fn targets(&self, kind: TaskLinkKind) -> Vec<TaskId> {
        if kind == TaskLinkKind::Needs {
            return self.depends_on.clone();
        }
        self.links
            .iter()
            .filter(|link| link.kind == kind)
            .map(|link| link.task)
            .collect()
    }

    fn add_target(&mut self, kind: TaskLinkKind, other: TaskId) {
        if kind == TaskLinkKind::Needs {
            self.depends_on.push(other);
        } else {
            self.links.push(TaskLink { kind, task: other });
        }
    }

    fn drop_target(&mut self, kind: TaskLinkKind, other: TaskId) -> bool {
        let before = self.targets(kind).len();
        if kind == TaskLinkKind::Needs {
            self.depends_on.retain(|id| *id != other);
        } else {
            self.links
                .retain(|link| link.kind != kind || link.task != other);
        }
        self.targets(kind).len() != before
    }
}

/// Links or unlinks `task` and `other` among the `tasks` of one project. Returns the task
/// that has to be stored, or `None` when the link already is as asked.
///
/// # Errors
/// Returns [`DomainError::Invalid`] for a task that is not among `tasks`, a link to itself,
/// a circle of `needs` or `follow_up_of`, a twenty-first link, or removing one that is not
/// there.
pub fn change_link(
    tasks: &[Task],
    task: TaskId,
    other: TaskId,
    kind: TaskLinkKind,
    remove: bool,
) -> Result<Option<Task>, DomainError> {
    let find = |id: TaskId| {
        tasks
            .iter()
            .find(|task| task.id == id)
            .ok_or_else(|| invalid("both tasks must be in the same project"))
    };
    let (source, target) = (find(task)?, find(other)?);
    if task == other {
        return Err(invalid("a task cannot be linked to itself"));
    }
    if remove {
        let mut changed = source.clone();
        if changed.drop_target(kind, other) {
            return Ok(Some(changed));
        }
        let mut changed = target.clone();
        if kind == TaskLinkKind::With && changed.drop_target(kind, task) {
            return Ok(Some(changed));
        }
        return Err(invalid("there is no such link"));
    }
    let linked = source.targets(kind).contains(&other)
        || (kind == TaskLinkKind::With && target.targets(kind).contains(&task));
    if linked {
        return Ok(None);
    }
    if kind != TaskLinkKind::With && reaches(tasks, other, task, kind) {
        return Err(invalid("that would make a circle"));
    }
    if source.targets(kind).len() >= LINKS_MAX {
        return Err(invalid("a task holds 20 links of one kind"));
    }
    let mut changed = source.clone();
    changed.add_target(kind, other);
    Ok(Some(changed))
}

/// Whether following `kind` links from `from` ever arrives at `goal`.
fn reaches(tasks: &[Task], from: TaskId, goal: TaskId, kind: TaskLinkKind) -> bool {
    let mut seen = Vec::new();
    let mut open = vec![from];
    while let Some(id) = open.pop() {
        if id == goal {
            return true;
        }
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        if let Some(task) = tasks.iter().find(|task| task.id == id) {
            open.extend(task.targets(kind));
        }
    }
    false
}

fn invalid(reason: &'static str) -> DomainError {
    DomainError::Invalid {
        field: "link",
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ProjectId, RoleName, TaskSpec, TaskTitle};
    use uuid::Uuid;

    fn tasks() -> Vec<Task> {
        (1..=3)
            .map(|number| {
                Task::new(
                    TaskId::from_uuid(Uuid::from_u128(number)),
                    ProjectId::from_uuid(Uuid::nil()),
                    TaskTitle::new("Part").unwrap(),
                    TaskSpec::default(),
                    RoleName::new("core").unwrap(),
                )
            })
            .collect()
    }

    fn change(
        tasks: &mut [Task],
        (task, other): (usize, usize),
        kind: TaskLinkKind,
        remove: bool,
    ) -> Result<bool, DomainError> {
        let changed = change_link(tasks, tasks[task].id, tasks[other].id, kind, remove)?;
        let stored = changed.is_some();
        if let Some(changed) = changed {
            let at = tasks.iter().position(|task| task.id == changed.id).unwrap();
            tasks[at] = changed;
        }
        Ok(stored)
    }

    #[test]
    fn needs_and_follow_ups_never_make_a_circle() {
        for kind in [TaskLinkKind::Needs, TaskLinkKind::FollowUpOf] {
            let mut tasks = tasks();
            assert!(change(&mut tasks, (0, 1), kind, false).unwrap());
            assert!(change(&mut tasks, (1, 2), kind, false).unwrap());

            assert!(change(&mut tasks, (2, 0), kind, false).is_err());
            assert!(change(&mut tasks, (1, 0), kind, false).is_err());
            assert!(change(&mut tasks, (0, 0), kind, false).is_err());
            assert!(!change(&mut tasks, (0, 1), kind, false).unwrap());
        }
    }

    #[test]
    fn needs_is_kept_as_a_dependency() {
        let mut tasks = tasks();
        change(&mut tasks, (0, 1), TaskLinkKind::Needs, false).unwrap();

        assert_eq!(tasks[0].depends_on(), [tasks[1].id]);
        assert_eq!(tasks[0].links(), []);
    }

    #[test]
    fn together_holds_for_both_and_goes_from_either_side() {
        let mut tasks = tasks();
        let kind = TaskLinkKind::With;
        assert!(change(&mut tasks, (0, 1), kind, false).unwrap());
        assert!(!change(&mut tasks, (1, 0), kind, false).unwrap());

        assert_eq!(tasks[0].linked_with(&tasks), [tasks[1].id]);
        assert_eq!(tasks[1].linked_with(&tasks), [tasks[0].id]);
        assert!(change(&mut tasks, (1, 0), kind, true).unwrap());
        assert_eq!(tasks[0].linked_with(&tasks), []);
        assert!(change(&mut tasks, (0, 1), kind, true).is_err());
    }

    #[test]
    fn a_task_of_elsewhere_is_refused() {
        let tasks = tasks();
        let elsewhere = TaskId::from_uuid(Uuid::from_u128(99));

        let refused = change_link(&tasks, tasks[0].id, elsewhere, TaskLinkKind::With, false);

        assert!(refused.is_err());
    }
}
