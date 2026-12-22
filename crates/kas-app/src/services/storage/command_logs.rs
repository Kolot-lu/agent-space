//! Inject command-log files from the data dir into a storage scan (category "command logs").

use crate::ports::{RunLogStore, ScannedNode};
use kas_domain::{ProjectId, StorageItemKind};
use std::sync::Arc;

/// Appends `command-logs/*.log` nodes (Artifact kind) for the project when a store is bound.
pub(super) fn append_command_log_nodes(
    store: Option<&Arc<dyn RunLogStore>>,
    project: ProjectId,
    items: &mut Vec<ScannedNode>,
) {
    let Some(store) = store else {
        return;
    };
    let Ok(logs) = store.list_project(project) else {
        return;
    };
    for (rel_path, abs_path, bytes, modified_at) in logs {
        items.push(ScannedNode {
            kind: StorageItemKind::Artifact,
            rel_path,
            abs_path,
            bytes,
            modified_at,
            children: Vec::new(),
            dirty: false,
            unmerged: false,
        });
    }
}
