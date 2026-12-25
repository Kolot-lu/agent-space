//! Undo applied changeset items, newest index first.

use super::apply::undo_kind;
use super::pick::{indices_where, item_at};
use super::service::ChangesetService;
use crate::{AppError, AppResult};
use kas_domain::{Changeset, ItemStatus};

impl ChangesetService {
    /// Tries every selected Applied or partly applied (Failed) item that has undo data.
    pub(super) async fn undo_selected(
        &self,
        sheet: &mut Changeset,
        index: Option<u16>,
    ) -> Option<AppError> {
        let mut indices = indices_where(sheet, index, |item| {
            matches!(
                item.status(),
                ItemStatus::Applied | ItemStatus::Failed { .. }
            ) && item.undo().is_some()
        });
        indices.sort_unstable_by(|left, right| right.cmp(left));
        let mut first_error = None;
        for item_index in indices {
            if let Err(err) = self.undo_one(sheet, item_index).await
                && first_error.is_none()
            {
                first_error = Some(err);
            }
        }
        first_error
    }

    async fn undo_one(&self, sheet: &mut Changeset, index: u16) -> AppResult<()> {
        let Some(undo) = item_at(sheet, index)?.undo().cloned() else {
            return Ok(());
        };
        undo_kind(&self.deps, &self.targets, sheet.project(), &undo).await?;
        sheet.mark(index, ItemStatus::Undone, None, self.deps.clock.now())?;
        Ok(())
    }
}
