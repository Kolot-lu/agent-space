//! [`PlanNode`] aggregate: validated constructors and field access.

use super::node::{NodeInput, PlanNodeKind, PlanPath, Reconciliation, SourceRef};
use super::validate::{
    check_parent_presence, normalize_title, validate_decisions, validate_description,
    validate_paths, validate_source, validate_stack,
};
use crate::{DomainError, MemoryRecordId, PlanNodeId, ProjectId, RepoId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Node of a project plan tree. Status is derived, never stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanNode {
    id: PlanNodeId,
    project: ProjectId,
    parent: Option<PlanNodeId>,
    kind: PlanNodeKind,
    title: String,
    description: String,
    stack: Vec<String>,
    paths: Vec<PlanPath>,
    decisions: Vec<MemoryRecordId>,
    repo: Option<RepoId>,
    order: u32,
    source: Option<SourceRef>,
    reconciliation: Option<Reconciliation>,
    reconciliation_accepted: bool,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl PlanNode {
    /// Creates a node. `created_at` and `updated_at` are `now`.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when fields fail their rules or the parent/kind pairing
    /// is illegal without a parent kind (product ⇔ no parent).
    pub fn new(
        id: PlanNodeId,
        project: ProjectId,
        input: NodeInput,
        order: u32,
        now: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        Self::restore(
            id,
            project,
            input.kind,
            input.parent,
            order,
            input.title,
            input.description,
            input.stack,
            input.paths,
            input.decisions,
            input.repo,
            None,
            None,
            false,
            now,
            now,
        )
    }

    /// Rebuilds a node from stored fields after the same validation as [`Self::new`].
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when fields fail their rules.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: PlanNodeId,
        project: ProjectId,
        kind: PlanNodeKind,
        parent: Option<PlanNodeId>,
        order: u32,
        title: String,
        description: String,
        stack: Vec<String>,
        paths: Vec<PlanPath>,
        decisions: Vec<MemoryRecordId>,
        repo: Option<RepoId>,
        source: Option<SourceRef>,
        reconciliation: Option<Reconciliation>,
        reconciliation_accepted: bool,
        created_at: OffsetDateTime,
        updated_at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        check_parent_presence(kind, parent.is_some())?;
        let mut title = title;
        title = normalize_title(&title)?;
        validate_description(&description)?;
        let stack = validate_stack(stack)?;
        let paths = validate_paths(paths)?;
        validate_decisions(&decisions)?;
        if let Some(source) = &source {
            validate_source(source)?;
        }
        Ok(Self {
            id,
            project,
            parent,
            kind,
            title,
            description,
            stack,
            paths,
            decisions,
            repo,
            order,
            source,
            reconciliation,
            reconciliation_accepted,
            created_at,
            updated_at,
        })
    }

    /// Replaces editable fields. Id, project and `created_at` stay fixed.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when fields fail their rules.
    pub fn update(
        &mut self,
        input: NodeInput,
        order: u32,
        now: OffsetDateTime,
    ) -> Result<(), DomainError> {
        let rebuilt = Self::restore(
            self.id,
            self.project,
            input.kind,
            input.parent,
            order,
            input.title,
            input.description,
            input.stack,
            input.paths,
            input.decisions,
            input.repo,
            self.source.clone(),
            self.reconciliation,
            self.reconciliation_accepted,
            self.created_at,
            now,
        )?;
        *self = rebuilt;
        Ok(())
    }

    /// Sets or clears the import source.
    pub fn set_source(&mut self, source: Option<SourceRef>) {
        self.source = source;
    }

    /// Sets or clears reconciliation and whether the user accepted a mismatch.
    pub fn set_reconciliation(
        &mut self,
        value: Option<Reconciliation>,
        accepted: bool,
        now: OffsetDateTime,
    ) {
        self.reconciliation = value;
        self.reconciliation_accepted = accepted;
        self.updated_at = now;
    }

    /// True when reconciliation is an unaccepted mismatch.
    #[must_use]
    pub fn needs_check(&self) -> bool {
        self.reconciliation.is_some_and(Reconciliation::is_mismatch)
            && !self.reconciliation_accepted
    }

    /// Node identifier.
    #[must_use]
    pub fn id(&self) -> PlanNodeId {
        self.id
    }
    /// Owning project.
    #[must_use]
    pub fn project(&self) -> ProjectId {
        self.project
    }
    /// Parent node, if any.
    #[must_use]
    pub fn parent(&self) -> Option<PlanNodeId> {
        self.parent
    }
    /// Node kind.
    #[must_use]
    pub fn kind(&self) -> PlanNodeKind {
        self.kind
    }
    /// Title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }
    /// Description.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }
    /// Stack labels.
    #[must_use]
    pub fn stack(&self) -> &[String] {
        &self.stack
    }
    /// Linked paths.
    #[must_use]
    pub fn paths(&self) -> &[PlanPath] {
        &self.paths
    }
    /// Linked decisions.
    #[must_use]
    pub fn decisions(&self) -> &[MemoryRecordId] {
        &self.decisions
    }
    /// Primary repository.
    #[must_use]
    pub fn repo(&self) -> Option<RepoId> {
        self.repo
    }
    /// Sibling order.
    #[must_use]
    pub fn order(&self) -> u32 {
        self.order
    }
    /// Import origin.
    #[must_use]
    pub fn source(&self) -> Option<&SourceRef> {
        self.source.as_ref()
    }
    /// Last reconciliation result.
    #[must_use]
    pub fn reconciliation(&self) -> Option<Reconciliation> {
        self.reconciliation
    }
    /// Whether a mismatch was accepted.
    #[must_use]
    pub fn reconciliation_accepted(&self) -> bool {
        self.reconciliation_accepted
    }
    /// Creation time.
    #[must_use]
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }
    /// Last update time.
    #[must_use]
    pub fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }
}
