//! Best-effort automatic checkpoints after status changes.

use super::super::agent_worktree::{CheckoutResolution, resolve_agent_checkouts};
use super::multi;
use crate::Deps;
use kas_domain::Task;

/// Labels used by automatic checkpoints after workflow commands.
pub(crate) const LABEL_BEFORE_START: &str = "Before work started";
pub(crate) const LABEL_SUBMITTED: &str = "Submitted for review";
pub(crate) const LABEL_SENT_BACK: &str = "Sent back for changes";

/// Creates a checkpoint when the task assignee has a worktree; never fails the caller.
pub(crate) async fn maybe_auto_checkpoint(deps: &Deps, task: &Task, label: &str) {
    let resolution = match resolve_agent_checkouts(deps, task).await {
        Ok(resolution) => resolution,
        Err(err) => {
            tracing::warn!(%err, "auto checkpoint: resolve worktree failed");
            return;
        }
    };
    let CheckoutResolution::Worktrees { checkouts, .. } = resolution else {
        return;
    };
    if checkouts.is_empty() {
        return;
    }
    let task_id = task.id().to_string();
    if let Err(err) = multi::create_on_all(deps, &checkouts, &task_id, label).await {
        tracing::warn!(%err, label, "auto checkpoint failed");
    }
}
