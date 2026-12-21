//! Plan node, phase and task chunks kept in the search index.

use super::MemoryService;
use super::lookup_project;
use crate::ports::PlanRepo;
use crate::{AppEvent, AppResult};
use kas_domain::{
    Chunk, ChunkSource, Phase, PlanNode, PlanNodeKind, PlanRef, ProjectId, SearchKind, Task,
    TaskSpec,
};
use std::collections::HashSet;

const PLAN_PREFIX: &str = "plan:";

impl MemoryService {
    /// Rebuilds plan search chunks for `project`. Returns how many chunks were written.
    ///
    /// Unchanged keys stay put. Keys under `plan:` that are no longer wanted are removed.
    /// Without [`Self::with_plans`] this is a no-op and returns 0.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or port failures.
    pub async fn index_plan(&self, project: ProjectId) -> AppResult<u32> {
        let Some(plans) = self.plans.as_deref() else {
            return Ok(0);
        };
        lookup_project(&self.deps, project).await?;
        let wanted = self.wanted_plan_chunks(plans, project).await?;
        let existing = self.memory.search.chunk_keys(project, PLAN_PREFIX).await?;
        let written = self
            .write_new_plan_chunks(project, &wanted, &existing)
            .await?;
        let removed = self
            .drop_stale_plan_chunks(project, &wanted, &existing)
            .await?;
        if written > 0 || removed > 0 {
            self.deps.bus.publish(AppEvent::MemoryChanged { project });
        }
        Ok(written)
    }

    async fn wanted_plan_chunks(
        &self,
        plans: &dyn PlanRepo,
        project: ProjectId,
    ) -> AppResult<Vec<Chunk>> {
        let mut chunks = Vec::new();
        for node in plans.nodes(project).await? {
            chunks.push(node_chunk(&node));
        }
        for phase in plans.phases(project).await? {
            chunks.push(phase_chunk(&phase));
        }
        for task in self.deps.tasks.list_by_project(project).await? {
            if task_indexed(&task) {
                chunks.push(task_chunk(&task));
            }
        }
        Ok(chunks)
    }

    async fn write_new_plan_chunks(
        &self,
        project: ProjectId,
        wanted: &[Chunk],
        existing: &[String],
    ) -> AppResult<u32> {
        let present: HashSet<&str> = existing.iter().map(String::as_str).collect();
        let fresh: Vec<Chunk> = wanted
            .iter()
            .filter(|chunk| !present.contains(chunk.key.as_str()))
            .cloned()
            .collect();
        if fresh.is_empty() {
            return Ok(0);
        }
        self.memory.search.upsert_chunks(project, &fresh).await?;
        Ok(u32::try_from(fresh.len()).unwrap_or(u32::MAX))
    }

    async fn drop_stale_plan_chunks(
        &self,
        project: ProjectId,
        wanted: &[Chunk],
        existing: &[String],
    ) -> AppResult<u32> {
        let keep: HashSet<&str> = wanted.iter().map(|chunk| chunk.key.as_str()).collect();
        let stale: Vec<String> = existing
            .iter()
            .filter(|key| !keep.contains(key.as_str()))
            .cloned()
            .collect();
        if stale.is_empty() {
            return Ok(0);
        }
        self.memory.search.remove_chunks(project, &stale).await?;
        Ok(u32::try_from(stale.len()).unwrap_or(u32::MAX))
    }
}

fn node_chunk(node: &PlanNode) -> Chunk {
    let text = node_text(node);
    let source = PlanRef::Node(node.id());
    Chunk {
        key: source.chunk_key(&text),
        kind: SearchKind::Plan,
        source: ChunkSource::Plan(source),
        path: node.paths().first().map(|path| path.path.clone()),
        repo: node.paths().first().and_then(|path| path.repo),
        title: node.title().to_owned(),
        text,
    }
}

fn phase_chunk(phase: &Phase) -> Chunk {
    let text = phase_text(phase);
    let source = PlanRef::Phase(phase.id());
    Chunk {
        key: source.chunk_key(&text),
        kind: SearchKind::Plan,
        source: ChunkSource::Plan(source),
        path: None,
        repo: None,
        title: format!("Phase {}: {}", phase.number(), phase.name()),
        text,
    }
}

fn task_chunk(task: &Task) -> Chunk {
    let text = task_text(task);
    let source = PlanRef::Task(task.id());
    Chunk {
        key: source.chunk_key(&text),
        kind: SearchKind::Plan,
        source: ChunkSource::Plan(source),
        path: task.spec().files.first().cloned(),
        repo: None,
        title: task.title().as_str().to_owned(),
        text,
    }
}

fn node_text(node: &PlanNode) -> String {
    let mut parts = vec![format!("{} [{}]", node.title(), kind_label(node.kind()))];
    push_nonempty(&mut parts, node.description());
    if !node.stack().is_empty() {
        parts.push(node.stack().join(" "));
    }
    if !node.paths().is_empty() {
        parts.push(
            node.paths()
                .iter()
                .map(|path| path.path.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    parts.join("\n")
}

fn phase_text(phase: &Phase) -> String {
    let mut parts = vec![format!("Phase {}: {}", phase.number(), phase.name())];
    push_nonempty(&mut parts, phase.goal());
    for item in phase.exit_criteria() {
        push_nonempty(&mut parts, item);
    }
    parts.join("\n")
}

fn task_text(task: &Task) -> String {
    let mut parts = vec![task.title().as_str().to_owned()];
    append_spec(&mut parts, task.spec());
    parts.join("\n")
}

fn append_spec(parts: &mut Vec<String>, spec: &TaskSpec) {
    push_nonempty(parts, &spec.description);
    for step in &spec.steps {
        push_nonempty(parts, step);
    }
    for file in &spec.files {
        push_nonempty(parts, file);
    }
    for item in &spec.acceptance {
        push_nonempty(parts, item);
    }
}

fn task_indexed(task: &Task) -> bool {
    spec_nonempty(task.spec()) || !task.nodes().is_empty() || task.phase_id().is_some()
}

fn spec_nonempty(spec: &TaskSpec) -> bool {
    !spec.description.trim().is_empty()
        || spec.steps.iter().any(|item| !item.trim().is_empty())
        || spec.files.iter().any(|item| !item.trim().is_empty())
        || spec.acceptance.iter().any(|item| !item.trim().is_empty())
}

fn kind_label(kind: PlanNodeKind) -> &'static str {
    match kind {
        PlanNodeKind::Product => "product",
        PlanNodeKind::Area => "area",
        PlanNodeKind::Module => "module",
        PlanNodeKind::Feature => "feature",
    }
}

fn push_nonempty(parts: &mut Vec<String>, value: &str) {
    if !value.trim().is_empty() {
        parts.push(value.to_owned());
    }
}
