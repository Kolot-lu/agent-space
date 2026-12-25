//! Batches of settings changes: classified items, status transitions and undo data.

mod class_rules;
mod copy_target;
mod item;
mod kind;

pub use item::{ChangeItem, ItemStatus, UndoData};
pub use kind::{ChangeAuthor, ChangeClass, ChangeKind, is_repo_relative_target};

use crate::{AutonomyPolicy, ChangesetId, DomainError, ProjectId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const REASON_MAX_CHARS: usize = 500;
const ITEMS_MIN: usize = 1;
const ITEMS_MAX: usize = 200;

/// A batch of settings changes proposed by the user, an agent, a client or the system.
///
/// Reload from storage with serde; there are no public setters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changeset {
    id: ChangesetId,
    project: ProjectId,
    author: ChangeAuthor,
    reason: String,
    items: Vec<ChangeItem>,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl Changeset {
    /// Builds a changeset: trims `reason`, classifies every kind, and leaves every item Pending.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `reason` is empty or longer than 500 characters
    /// after trimming, or when `kinds` is empty or longer than 200 items.
    pub fn new(
        id: ChangesetId,
        project: ProjectId,
        author: ChangeAuthor,
        reason: String,
        kinds: Vec<ChangeKind>,
        current: &AutonomyPolicy,
        at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        let reason = normalize_reason(reason)?;
        if kinds.len() < ITEMS_MIN {
            return Err(DomainError::Invalid {
                field: "items",
                reason: "must not be empty",
            });
        }
        if kinds.len() > ITEMS_MAX {
            return Err(DomainError::Invalid {
                field: "items",
                reason: "too many",
            });
        }
        let mut items = Vec::with_capacity(kinds.len());
        for (offset, kind) in kinds.into_iter().enumerate() {
            let index = u16::try_from(offset).map_err(|_| DomainError::Invalid {
                field: "items",
                reason: "too many",
            })?;
            kind.validate()?;
            let class = kind.class(current);
            items.push(ChangeItem::new(index, kind, class));
        }
        Ok(Self {
            id,
            project,
            author,
            reason,
            items,
            created_at: at,
            updated_at: at,
        })
    }

    /// Changeset identifier.
    #[must_use]
    pub const fn id(&self) -> ChangesetId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Who proposed the changeset.
    #[must_use]
    pub fn author(&self) -> &ChangeAuthor {
        &self.author
    }

    /// Trimmed reason text.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// Items in index order.
    #[must_use]
    pub fn items(&self) -> &[ChangeItem] {
        &self.items
    }

    /// When the changeset was created.
    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// When an item last changed.
    #[must_use]
    pub const fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }

    /// True when any item is still [`ItemStatus::Pending`].
    #[must_use]
    pub fn open(&self) -> bool {
        self.items
            .iter()
            .any(|item| matches!(item.status(), ItemStatus::Pending))
    }

    /// Moves item `index` to `status` when the transition is legal.
    ///
    /// Pending → Applied | Rejected | Failed; Applied or Failed → Undone only when the item has
    /// undo data; Failed → Pending. Marking Applied stores `undo`; marking Failed stores it when
    /// given (a partly applied item) and keeps earlier undo data otherwise.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `index` is unknown or the transition is illegal.
    pub fn mark(
        &mut self,
        index: u16,
        status: ItemStatus,
        undo: Option<UndoData>,
        at: OffsetDateTime,
    ) -> Result<(), DomainError> {
        let item = self
            .items
            .iter_mut()
            .find(|item| item.index() == index)
            .ok_or(DomainError::Invalid {
                field: "index",
                reason: "unknown item",
            })?;
        apply_transition(item, status, undo)?;
        self.updated_at = at;
        Ok(())
    }
}

fn normalize_reason(reason: String) -> Result<String, DomainError> {
    let trimmed = reason.trim();
    let len = trimmed.chars().count();
    if len == 0 {
        return Err(DomainError::Invalid {
            field: "reason",
            reason: "must not be empty",
        });
    }
    if len > REASON_MAX_CHARS {
        return Err(DomainError::Invalid {
            field: "reason",
            reason: "too long",
        });
    }
    if trimmed.len() == reason.len() {
        Ok(reason)
    } else {
        Ok(trimmed.to_owned())
    }
}

fn apply_transition(
    item: &mut ChangeItem,
    status: ItemStatus,
    undo: Option<UndoData>,
) -> Result<(), DomainError> {
    match (item.status(), &status) {
        (ItemStatus::Pending, ItemStatus::Applied) => {
            item.set_undo(undo);
            item.set_status(status);
            Ok(())
        }
        (ItemStatus::Pending, ItemStatus::Failed { .. }) => {
            // A partly applied item keeps undo data for what it did store.
            if undo.is_some() {
                item.set_undo(undo);
            }
            item.set_status(status);
            Ok(())
        }
        (ItemStatus::Pending, ItemStatus::Rejected)
        | (ItemStatus::Failed { .. }, ItemStatus::Pending) => {
            item.set_status(status);
            Ok(())
        }
        (ItemStatus::Applied | ItemStatus::Failed { .. }, ItemStatus::Undone)
            if item.undo().is_some() =>
        {
            item.set_status(status);
            Ok(())
        }
        _ => Err(DomainError::Invalid {
            field: "status",
            reason: "illegal transition",
        }),
    }
}

#[cfg(test)]
mod test_helpers;
#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "tests_copy.rs"]
mod tests_copy;
#[cfg(test)]
#[path = "tests_flow.rs"]
mod tests_flow;
#[cfg(test)]
#[path = "tests_repos.rs"]
mod tests_repos;
#[cfg(test)]
#[path = "tests_skills.rs"]
mod tests_skills;
