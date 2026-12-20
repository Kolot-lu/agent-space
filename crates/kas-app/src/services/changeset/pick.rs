//! Item lookup and status checks used by changeset mutations.

use crate::{AppError, AppResult};
use kas_domain::{Changeset, ItemStatus};

pub(super) fn require_pending(sheet: &Changeset, index: Option<u16>) -> AppResult<()> {
    let Some(index) = index else {
        return Ok(());
    };
    let item = item_at(sheet, index)?;
    if matches!(item.status(), ItemStatus::Pending) {
        Ok(())
    } else {
        Err(invalid_status())
    }
}

pub(super) fn indices_where(
    sheet: &Changeset,
    index: Option<u16>,
    keep: impl Fn(&kas_domain::ChangeItem) -> bool,
) -> Vec<u16> {
    sheet
        .items()
        .iter()
        .filter(|item| keep(item) && index.is_none_or(|want| item.index() == want))
        .map(kas_domain::ChangeItem::index)
        .collect()
}

pub(super) fn item_at(sheet: &Changeset, index: u16) -> AppResult<&kas_domain::ChangeItem> {
    sheet
        .items()
        .iter()
        .find(|item| item.index() == index)
        .ok_or(AppError::Domain(kas_domain::DomainError::Invalid {
            field: "index",
            reason: "unknown item",
        }))
}

pub(super) fn invalid_status() -> AppError {
    AppError::Domain(kas_domain::DomainError::Invalid {
        field: "status",
        reason: "item is not pending",
    })
}

pub(super) fn not_failed() -> AppError {
    AppError::Domain(kas_domain::DomainError::Invalid {
        field: "status",
        reason: "item is not failed",
    })
}
