//! Authored memory records: never edited in place, superseded by a successor.

use super::validate::{normalize_tags, normalize_title, validate_body, validate_links};
use crate::{DomainError, MemoryRecordId, ProjectId, Sender, TaskId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Kind of an authored memory record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    /// A project decision.
    Decision,
    /// A pointer to a contract.
    Contract,
    /// A durable fact.
    Fact,
    /// A known issue.
    KnownIssue,
    /// A learning from completed work.
    Learning,
    /// A project rule (starts [`RecordStatus::Proposed`]).
    Rule,
}

/// Lifecycle of a memory record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordStatus {
    /// Live and eligible for search and packs.
    Active,
    /// Awaiting confirmation (rules).
    Proposed,
    /// Replaced by a successor.
    Superseded,
    /// Withdrawn. Search and packs drop retired records.
    Retired,
}

impl RecordStatus {
    const fn name(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Proposed => "proposed",
            Self::Superseded => "superseded",
            Self::Retired => "retired",
        }
    }
}

/// Outgoing link from a record to a path, task or other record.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RecordLink {
    /// Repo-relative path with `/` separators.
    Path(String),
    /// Linked task.
    Task(TaskId),
    /// Linked record.
    Record(MemoryRecordId),
}

/// Unvalidated input for creating a record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewRecord {
    /// Record kind.
    pub kind: MemoryKind,
    /// Title, trimmed to 1..=120 characters.
    pub title: String,
    /// Body, 1..=4000 characters.
    pub body: String,
    /// Tags, at most 12, each `[a-z0-9-]{1,32}` after lower-casing.
    pub tags: Vec<String>,
    /// Links, at most 20.
    pub links: Vec<RecordLink>,
}

/// Authored knowledge record. Fields are private; constructors validate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryRecord {
    id: MemoryRecordId,
    project: ProjectId,
    kind: MemoryKind,
    pub(super) title: String,
    pub(super) body: String,
    pub(super) tags: Vec<String>,
    links: Vec<RecordLink>,
    status: RecordStatus,
    author: Sender,
    created_at: OffsetDateTime,
    supersedes: Option<MemoryRecordId>,
    superseded_by: Option<MemoryRecordId>,
}

impl MemoryRecord {
    /// Creates a record. Status is [`RecordStatus::Active`], or [`RecordStatus::Proposed`] for rules.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when title, body, tags or links fail their rules.
    pub fn new(
        id: MemoryRecordId,
        project: ProjectId,
        author: Sender,
        input: NewRecord,
        now: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        let status = initial_status(input.kind);
        Self::restore(
            id,
            project,
            input.kind,
            input.title,
            input.body,
            input.tags,
            input.links,
            status,
            author,
            now,
            None,
            None,
        )
    }

    /// Rebuilds a record from stored fields after the same validation as [`Self::new`].
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when title, body, tags or links fail their rules.
    // Store restore lists every persisted field as a positional argument.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: MemoryRecordId,
        project: ProjectId,
        kind: MemoryKind,
        title: String,
        body: String,
        tags: Vec<String>,
        links: Vec<RecordLink>,
        status: RecordStatus,
        author: Sender,
        created_at: OffsetDateTime,
        supersedes: Option<MemoryRecordId>,
        superseded_by: Option<MemoryRecordId>,
    ) -> Result<Self, DomainError> {
        let mut title = title;
        title = normalize_title(&title)?;
        validate_body(&body)?;
        let tags = normalize_tags(tags)?;
        validate_links(&links)?;
        Ok(Self {
            id,
            project,
            kind,
            title,
            body,
            tags,
            links,
            status,
            author,
            created_at,
            supersedes,
            superseded_by,
        })
    }

    /// Builds a successor with the same kind, title, tags and links, and a new body.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the new body fails validation.
    pub fn successor(
        &self,
        id: MemoryRecordId,
        body: String,
        author: Sender,
        now: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        Self::new(
            id,
            self.project,
            author,
            NewRecord {
                kind: self.kind,
                title: self.title.clone(),
                body,
                tags: self.tags.clone(),
                links: self.links.clone(),
            },
            now,
        )
        .map(|mut next| {
            next.supersedes = Some(self.id);
            next
        })
    }

    /// Marks this record superseded by `by`. Only [`RecordStatus::Active`] records may change.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the record is not active.
    pub fn mark_superseded(&mut self, by: MemoryRecordId) -> Result<(), DomainError> {
        if self.status != RecordStatus::Active {
            return Err(DomainError::InvalidTransition {
                machine: "memory_record",
                from: self.status.name(),
                command: "mark_superseded",
            });
        }
        self.status = RecordStatus::Superseded;
        self.superseded_by = Some(by);
        Ok(())
    }

    /// Activates a proposed rule (`Proposed` → `Active`). Only [`MemoryKind::Rule`] records may change.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the record is not a rule, or
    /// [`DomainError::InvalidTransition`] when the record is not proposed.
    pub fn activate(&mut self) -> Result<(), DomainError> {
        if self.kind != MemoryKind::Rule {
            return Err(DomainError::Invalid {
                field: "kind",
                reason: "only rules can be activated",
            });
        }
        if self.status != RecordStatus::Proposed {
            return Err(DomainError::InvalidTransition {
                machine: "memory_record",
                from: self.status.name(),
                command: "activate",
            });
        }
        self.status = RecordStatus::Active;
        Ok(())
    }

    /// Withdraws an [`RecordStatus::Active`] or [`RecordStatus::Proposed`] record.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the record is already superseded or retired.
    pub fn retire(&mut self) -> Result<(), DomainError> {
        match self.status {
            RecordStatus::Active | RecordStatus::Proposed => {
                self.status = RecordStatus::Retired;
                Ok(())
            }
            RecordStatus::Superseded | RecordStatus::Retired => {
                Err(DomainError::InvalidTransition {
                    machine: "memory_record",
                    from: self.status.name(),
                    command: "retire",
                })
            }
        }
    }

    /// Puts a retired rule back up for review (`Retired` → `Proposed`).
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the record is not a rule, or
    /// [`DomainError::InvalidTransition`] when the record is not retired.
    pub fn reopen(&mut self) -> Result<(), DomainError> {
        if self.kind != MemoryKind::Rule {
            return Err(DomainError::Invalid {
                field: "kind",
                reason: "only rules can be reopened",
            });
        }
        if self.status != RecordStatus::Retired {
            return Err(DomainError::InvalidTransition {
                machine: "memory_record",
                from: self.status.name(),
                command: "reopen",
            });
        }
        self.status = RecordStatus::Proposed;
        Ok(())
    }

    /// True when the record is [`RecordStatus::Active`].
    #[must_use]
    pub fn is_live(&self) -> bool {
        self.status == RecordStatus::Active
    }

    /// Record identifier.
    #[must_use]
    pub fn id(&self) -> MemoryRecordId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub fn project(&self) -> ProjectId {
        self.project
    }

    /// Record kind.
    #[must_use]
    pub fn kind(&self) -> MemoryKind {
        self.kind
    }

    /// Title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Body.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// Tags.
    #[must_use]
    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    /// Links.
    #[must_use]
    pub fn links(&self) -> &[RecordLink] {
        &self.links
    }

    /// Lifecycle status.
    #[must_use]
    pub fn status(&self) -> RecordStatus {
        self.status
    }

    /// Author.
    #[must_use]
    pub fn author(&self) -> &Sender {
        &self.author
    }

    /// Creation time.
    #[must_use]
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// Record this one replaces, if any.
    #[must_use]
    pub fn supersedes(&self) -> Option<MemoryRecordId> {
        self.supersedes
    }

    /// Successor that replaced this record, if any.
    #[must_use]
    pub fn superseded_by(&self) -> Option<MemoryRecordId> {
        self.superseded_by
    }
}

fn initial_status(kind: MemoryKind) -> RecordStatus {
    if kind == MemoryKind::Rule {
        RecordStatus::Proposed
    } else {
        RecordStatus::Active
    }
}
