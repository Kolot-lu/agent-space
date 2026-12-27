//! Turn scanned nodes into classified [`kas_domain::StorageItem`]s and persist Auto timers.

use super::StorageService;
use crate::AppResult;
use crate::ports::ScannedNode;
use kas_domain::{
    Agent, AgentStatus, AgentWorkspace, ClassHint, Project, ProjectId, StorageClass, StorageItem,
    StorageItemId, StorageItemKind, StorageMark, classify_artifact, classify_cache, classify_other,
    classify_temp, classify_worktree,
};
use std::collections::HashMap;
use std::path::Path;
use time::OffsetDateTime;

#[derive(Clone, Copy)]
struct Agents<'a> {
    owners: &'a [Agent],
    present: &'a [Agent],
}

pub(super) async fn classify_nodes(
    service: &StorageService,
    project: &Project,
    nodes: Vec<ScannedNode>,
    agents: &[Agent],
    now: OffsetDateTime,
) -> AppResult<Vec<StorageItem>> {
    let marks = marks_map(service, project.id()).await?;
    // Present agents first, so a folder two agents used names the current one.
    let mut owners = agents.to_vec();
    owners.sort_by_key(Agent::is_removed);
    // A removed agent holds nothing any more; its checkouts are only still named after it.
    let mut present = owners.clone();
    present.retain(|agent| !agent.is_removed());
    let agents = Agents {
        owners: &owners,
        present: &present,
    };
    let mut items = Vec::new();
    for node in nodes {
        items.push(classify_one(service, project.id(), node, agents, &marks, now).await?);
    }
    Ok(items)
}

async fn classify_one(
    service: &StorageService,
    project: ProjectId,
    node: ScannedNode,
    agents: Agents<'_>,
    marks: &HashMap<String, StorageMark>,
    now: OffsetDateTime,
) -> AppResult<StorageItem> {
    let hint = hint_for(&node, agents.present, now);
    let (stored, approval_requested_by) = marks.get(&node.rel_path).map_or((None, None), |mark| {
        (mark.auto_since, mark.approval_requested_by)
    });
    sync_auto_mark(service, project, &node.rel_path, hint, stored, now).await?;
    let auto_since = if matches!(hint, ClassHint::Auto) {
        Some(stored.unwrap_or(now))
    } else {
        None
    };
    let mut children = Vec::new();
    for child in node.children {
        children.push(Box::pin(classify_one(service, project, child, agents, marks, now)).await?);
    }
    Ok(StorageItem {
        id: StorageItemId::from_project_path(project, &node.rel_path),
        project,
        kind: node.kind,
        rel_path: node.rel_path,
        bytes: node.bytes,
        class: hint.into_class(auto_since, now),
        agent: owner_agent(&node.abs_path, agents.owners),
        approval_requested_by,
        modified_at: node.modified_at,
        children,
    })
}

fn hint_for(node: &ScannedNode, agents: &[Agent], now: OffsetDateTime) -> ClassHint {
    match node.kind {
        StorageItemKind::Worktree => classify_worktree(
            worktree_attached(&node.abs_path, agents),
            node.dirty,
            node.unmerged,
        ),
        StorageItemKind::Cache => classify_cache(cache_in_use(&node.abs_path, agents)),
        StorageItemKind::Temp => classify_temp(temp_in_use(&node.rel_path, agents)),
        StorageItemKind::Artifact => classify_artifact(
            node.modified_at,
            now,
            artifact_agent_gone(&node.rel_path, agents),
        ),
        StorageItemKind::Other => classify_other(),
    }
}

fn worktree_attached(path: &Path, agents: &[Agent]) -> bool {
    agents.iter().any(|agent| {
        agent
            .workspace()
            .is_some_and(|workspace| checkout_matches(workspace, path))
    })
}

fn cache_in_use(path: &Path, agents: &[Agent]) -> bool {
    agents.iter().any(|agent| {
        agent_running(agent.status())
            && agent.workspace().is_some_and(|workspace| {
                workspace
                    .checkouts()
                    .iter()
                    .any(|checkout| path.starts_with(&checkout.path))
            })
    })
}

fn checkout_matches(workspace: &AgentWorkspace, path: &Path) -> bool {
    workspace
        .checkouts()
        .iter()
        .chain(workspace.read_only_checkouts())
        .any(|checkout| checkout.path == path)
}

fn temp_in_use(rel_path: &str, agents: &[Agent]) -> bool {
    let Some(name) = rel_path.strip_prefix("tmp/") else {
        return false;
    };
    agents
        .iter()
        .any(|agent| agent.name().as_str() == name && agent_running(agent.status()))
}

fn artifact_agent_gone(_rel_path: &str, agents: &[Agent]) -> bool {
    agents.is_empty()
}

fn agent_running(status: &AgentStatus) -> bool {
    !matches!(
        status,
        AgentStatus::Stopped
            | AgentStatus::Failed { .. }
            | AgentStatus::Created
            | AgentStatus::Paused
    )
}

fn owner_agent(path: &Path, agents: &[Agent]) -> Option<kas_domain::AgentId> {
    agents.iter().find_map(|agent| {
        agent
            .workspace()
            .filter(|workspace| checkout_matches(workspace, path))
            .map(|_| agent.id())
    })
}

async fn marks_map(
    service: &StorageService,
    project: ProjectId,
) -> AppResult<HashMap<String, StorageMark>> {
    let marks = service.deps.marks.get_all(project).await?;
    Ok(marks
        .into_iter()
        .map(|mark| (mark.rel_path.clone(), mark))
        .collect())
}

async fn sync_auto_mark(
    service: &StorageService,
    project: ProjectId,
    rel_path: &str,
    hint: ClassHint,
    stored: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> AppResult<()> {
    match hint {
        ClassHint::Auto if stored.is_none() => {
            service
                .deps
                .marks
                .set_auto_since(project, rel_path, now)
                .await
        }
        ClassHint::Auto => Ok(()),
        _ if stored.is_some() => service.deps.marks.clear_auto_since(project, rel_path).await,
        _ => Ok(()),
    }
}

/// Bytes by class. Nested Free caches of a Keep/Auto worktree count toward Free; the parent
/// contributes the remainder so totals are not double-counted.
pub(super) fn sum_classes(items: &[StorageItem]) -> (u64, u64, u64, u64) {
    let mut total = 0_u64;
    let mut free = 0_u64;
    let mut auto = 0_u64;
    let mut keep = 0_u64;
    for item in items {
        total = total.saturating_add(item.bytes);
        add_item(item, &mut free, &mut auto, &mut keep);
    }
    (total, free, auto, keep)
}

fn add_item(item: &StorageItem, free: &mut u64, auto: &mut u64, keep: &mut u64) {
    let child_bytes: u64 = item.children.iter().map(|child| child.bytes).sum();
    let own = item.bytes.saturating_sub(child_bytes);
    match item.class {
        StorageClass::Free => *free = free.saturating_add(own),
        StorageClass::Auto { .. } => *auto = auto.saturating_add(own),
        StorageClass::Keep { .. } => *keep = keep.saturating_add(own),
    }
    for child in &item.children {
        add_item(child, free, auto, keep);
    }
}
