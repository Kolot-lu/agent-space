//! Task ids as a tool takes them: in full, or as a short start that only one task has.

use crate::app::McpApp;
use crate::format::bad_args;
use crate::resolve::parse_task_id;
use kas_domain::{ProjectId, Task, TaskId};
use rmcp::ErrorData as McpError;

/// The fewest characters of an id a tool accepts.
pub(crate) const MIN_PREFIX: usize = 8;
const CANDIDATES_SHOWN: usize = 5;

/// The task `raw` names. A full id is taken as it is: the services check its project.
pub(crate) async fn task_id(
    app: &McpApp,
    project: ProjectId,
    raw: &str,
) -> Result<TaskId, McpError> {
    if let Ok(id) = parse_task_id(raw) {
        return Ok(id);
    }
    let tasks = app
        .tasks()
        .list(project)
        .await
        .map_err(|err| McpError::internal_error(err.to_string(), None))?;
    match_task(raw, &tasks).map_err(bad_args)
}

/// The one task of `tasks` whose id is or starts with `raw`.
pub(crate) fn match_task(raw: &str, tasks: &[Task]) -> Result<TaskId, String> {
    if let Ok(id) = parse_task_id(raw) {
        return Ok(id);
    }
    let needle = raw.trim().to_ascii_lowercase();
    if needle.len() < MIN_PREFIX {
        return Err(format!(
            "invalid task id: {raw} (give the id or at least its first {MIN_PREFIX} characters)"
        ));
    }
    let matches: Vec<&Task> = tasks
        .iter()
        .filter(|task| task.id().to_string().starts_with(&needle))
        .collect();
    match matches.as_slice() {
        [task] => Ok(task.id()),
        [] => Err(format!(
            "no task id starts with `{raw}`; list_tasks shows the ids"
        )),
        several => {
            let named: Vec<String> = several
                .iter()
                .take(CANDIDATES_SHOWN)
                .map(|task| format!("{} \"{}\"", task.id(), task.title().as_str()))
                .collect();
            let more = several.len().saturating_sub(CANDIDATES_SHOWN);
            let tail = if more == 0 {
                String::new()
            } else {
                format!(" and {more} more")
            };
            Err(format!(
                "task id `{raw}` is not unique: {}{tail}",
                named.join(", ")
            ))
        }
    }
}
