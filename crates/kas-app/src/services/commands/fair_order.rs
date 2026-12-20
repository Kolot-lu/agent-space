//! Round-robin heavy-queue order across projects.

use kas_domain::{CommandId, CommandRun, ProjectId};
use std::collections::{HashMap, VecDeque};

/// One queued heavy run used to compute fair order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct QueuedRun {
    pub(super) id: CommandId,
    pub(super) project: ProjectId,
}

/// Distinct projects, oldest waiting run first, rotated after `last_admitted`.
fn project_turns(queued: &[QueuedRun], last_admitted: Option<ProjectId>) -> Vec<ProjectId> {
    let mut projects = Vec::new();
    for run in queued {
        if !projects.contains(&run.project) {
            projects.push(run.project);
        }
    }
    rotate_after_last(&mut projects, last_admitted);
    projects
}

/// Interleaves one run per project turn; FIFO is kept inside each project.
pub(super) fn fair_order(queued: &[QueuedRun], last_admitted: Option<ProjectId>) -> Vec<CommandId> {
    let projects = project_turns(queued, last_admitted);
    let mut by_project = group_fifo(queued);
    interleave(&projects, &mut by_project)
}

/// First id in `order` whose project is not blocked. Missing runs are treated as ready.
pub(super) fn first_ready(
    order: &[CommandId],
    queued: &[QueuedRun],
    blocked: impl Fn(ProjectId) -> bool,
) -> Option<CommandId> {
    order.iter().copied().find(|id| {
        queued
            .iter()
            .find(|run| run.id == *id)
            .is_none_or(|run| !blocked(run.project))
    })
}

/// Places `id` first among `project`'s queued runs without jumping other projects.
pub(super) fn move_to_project_front(
    queue: &mut VecDeque<CommandId>,
    runs: &HashMap<CommandId, CommandRun>,
    id: CommandId,
    project: ProjectId,
) {
    let Some(original) = queue.iter().position(|queued| *queued == id) else {
        return;
    };
    queue.remove(original);
    let insert_at = queue
        .iter()
        .position(|queued| runs.get(queued).is_some_and(|run| run.project() == project))
        .unwrap_or(original.min(queue.len()));
    queue.insert(insert_at, id);
}

fn rotate_after_last(projects: &mut [ProjectId], last_admitted: Option<ProjectId>) {
    if projects.len() <= 1 {
        return;
    }
    let Some(last) = last_admitted else {
        return;
    };
    if let Some(index) = projects.iter().position(|project| *project == last) {
        projects.rotate_left(index.saturating_add(1));
    }
}

fn group_fifo(queued: &[QueuedRun]) -> HashMap<ProjectId, VecDeque<CommandId>> {
    let mut by_project: HashMap<ProjectId, VecDeque<CommandId>> = HashMap::new();
    for run in queued {
        by_project.entry(run.project).or_default().push_back(run.id);
    }
    by_project
}

fn interleave(
    projects: &[ProjectId],
    by_project: &mut HashMap<ProjectId, VecDeque<CommandId>>,
) -> Vec<CommandId> {
    let mut order = Vec::new();
    loop {
        let mut progressed = false;
        for project in projects {
            let Some(runs) = by_project.get_mut(project) else {
                continue;
            };
            if let Some(id) = runs.pop_front() {
                order.push(id);
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn cmd(n: u128) -> CommandId {
        CommandId::from_uuid(Uuid::from_u128(n))
    }

    fn project(n: u128) -> ProjectId {
        ProjectId::from_uuid(Uuid::from_u128(n))
    }

    fn run(id: u128, project_n: u128) -> QueuedRun {
        QueuedRun {
            id: cmd(id),
            project: project(project_n),
        }
    }

    fn ids(order: Vec<CommandId>) -> Vec<u128> {
        order.into_iter().map(|id| id.as_uuid().as_u128()).collect()
    }

    fn two_projects() -> Vec<QueuedRun> {
        vec![
            run(1, 1),
            run(2, 1),
            run(3, 1),
            run(4, 2),
            run(5, 2),
            run(6, 2),
        ]
    }

    #[test]
    fn three_and_three_interleaves_from_the_oldest_project() {
        assert_eq!(
            ids(fair_order(&two_projects(), None)),
            vec![1, 4, 2, 5, 3, 6]
        );
    }

    #[test]
    fn last_admitted_project_yields_the_next_turn() {
        assert_eq!(
            ids(fair_order(&two_projects(), Some(project(1)))),
            vec![4, 1, 5, 2, 6, 3]
        );
    }

    #[test]
    fn one_project_stays_fifo() {
        let queued = vec![run(1, 1), run(2, 1), run(3, 1)];
        assert_eq!(ids(fair_order(&queued, None)), vec![1, 2, 3]);
        assert_eq!(ids(fair_order(&queued, Some(project(1)))), vec![1, 2, 3]);
    }

    #[test]
    fn disk_blocked_project_is_skipped_and_others_keep_turning() {
        let queued = vec![run(1, 1), run(2, 1), run(3, 2), run(4, 3), run(5, 2)];
        let order = fair_order(&queued, None);
        assert_eq!(ids(order.clone()), vec![1, 3, 4, 2, 5]);
        let first = first_ready(&order, &queued, |project_id| project_id == project(1));
        assert_eq!(first, Some(cmd(3)));
        let rest: Vec<QueuedRun> = queued.into_iter().filter(|run| run.id != cmd(3)).collect();
        let next_order = fair_order(&rest, Some(project(2)));
        let second = first_ready(&next_order, &rest, |project_id| project_id == project(1));
        assert_eq!(second, Some(cmd(4)));
    }
}
