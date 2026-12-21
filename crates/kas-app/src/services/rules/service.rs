//! [`RulesService`] construction and shared loaders.

use super::types::RuleView;
use crate::ports::{PlanRepo, RuleRepo};
use crate::services::MemoryDeps;
use crate::services::lookup::not_found;
use crate::services::memory::persist_indexed;
use crate::{AppError, AppEvent, AppResult, Deps, ProjectScope};
use kas_domain::{
    BlobHash, MemoryKind, MemoryRecord, MemoryRecordId, PlanNode, PlanNodeId, ProjectId,
    RecordStatus, RuleMeta, RuleTarget, Task,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

/// Primary-repo path and tracked files used by staleness and import.
pub(super) struct FirstRepoFiles {
    pub root: PathBuf,
    pub tracked: Vec<(String, BlobHash)>,
}

/// Open proposals one sender may keep waiting for the user.
pub(super) const OPEN_PROPOSAL_CAP: usize = 5;

/// Use cases for project rules stored as memory records plus [`RuleMeta`].
pub struct RulesService {
    pub(super) deps: Deps,
    pub(super) memory: MemoryDeps,
    pub(super) rules: Arc<dyn RuleRepo>,
    pub(super) plans: Option<Arc<dyn PlanRepo>>,
}

impl RulesService {
    /// Builds the service over shared deps, memory ports and the rule-meta store.
    #[must_use]
    pub fn new(deps: Deps, memory: MemoryDeps, rules: Arc<dyn RuleRepo>) -> Self {
        Self {
            deps,
            memory,
            rules,
            plans: None,
        }
    }

    /// Loads plan nodes so [`Self::target_for_task`] can add ancestor modules.
    #[must_use]
    pub fn with_plans(mut self, plans: Arc<dyn PlanRepo>) -> Self {
        self.plans = Some(plans);
        self
    }

    /// Role, task nodes plus ancestors, and spec files for a task.
    ///
    /// # Errors
    /// Returns port failures while loading plan nodes.
    pub async fn target_for_task(&self, task: &Task) -> AppResult<RuleTarget> {
        let nodes = match self.plans.as_deref() {
            Some(plans) => expand_ancestors(&plans.nodes(task.project_id()).await?, task.nodes()),
            None => task.nodes().to_vec(),
        };
        Ok(RuleTarget {
            role: Some(task.role().clone()),
            nodes,
            files: task.spec().files.clone(),
        })
    }

    pub(super) async fn load_rule(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
    ) -> AppResult<(MemoryRecord, RuleMeta)> {
        let record = not_found("rule", id.to_string(), self.memory.records.get(id).await?)?;
        if record.kind() != MemoryKind::Rule
            || ProjectScope::Project(project).check_ref(&record).is_err()
        {
            return Err(AppError::NotFound {
                entity: "rule",
                id: id.to_string(),
            });
        }
        let meta = not_found("rule meta", id.to_string(), self.rules.get(id).await?)?;
        Ok((record, meta))
    }

    pub(super) async fn persist_record(&self, record: &MemoryRecord) -> AppResult<()> {
        persist_indexed(
            &self.deps,
            &*self.memory.records,
            &*self.memory.search,
            record.clone(),
        )
        .await
        .map(|_| ())
    }

    /// Tracked files of the project's primary repo, or `None` when the project has no repo.
    pub(super) async fn first_repo_files(
        &self,
        project: ProjectId,
    ) -> AppResult<Option<FirstRepoFiles>> {
        let loaded = crate::services::lookup::load_project(&self.deps, project).await?;
        let Some(repo) = loaded.primary_repo() else {
            return Ok(None);
        };
        let tracked = self.memory.files.tracked(repo.path()).await?;
        Ok(Some(FirstRepoFiles {
            root: repo.path().to_path_buf(),
            tracked,
        }))
    }

    pub(super) fn publish(&self, project: ProjectId) {
        self.deps.bus.publish(AppEvent::RulesChanged { project });
    }

    pub(super) async fn views_for(
        &self,
        project: ProjectId,
        statuses: &[RecordStatus],
    ) -> AppResult<Vec<RuleView>> {
        let records = self
            .memory
            .records
            .list(
                project,
                &crate::ports::RecordFilter {
                    kinds: vec![MemoryKind::Rule],
                    statuses: statuses.to_vec(),
                    tag: None,
                    path_prefix: None,
                    limit: usize::MAX,
                },
            )
            .await?;
        let mut views = Vec::new();
        for record in records {
            if let Some(meta) = self.rules.get(record.id()).await? {
                views.push(RuleView { record, meta });
            }
        }
        Ok(views)
    }
}

pub(super) fn expand_ancestors(all: &[PlanNode], start: &[PlanNodeId]) -> Vec<PlanNodeId> {
    let by_id: HashMap<PlanNodeId, &PlanNode> = all.iter().map(|node| (node.id(), node)).collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for id in start {
        let mut current = Some(*id);
        while let Some(node_id) = current {
            if !seen.insert(node_id) {
                break;
            }
            out.push(node_id);
            current = by_id.get(&node_id).and_then(|node| node.parent());
        }
    }
    out
}
