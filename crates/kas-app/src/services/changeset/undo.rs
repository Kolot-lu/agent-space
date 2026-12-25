//! Reject pending changeset items; undo applied ones, newest index first.

use super::apply::undo_kind;
use super::pick::{indices_where, item_at};
use super::secret_proposal::drop_rejected;
use super::service::ChangesetService;
use crate::{AppError, AppResult};
use kas_domain::{Changeset, ChangesetId, ItemStatus, ProjectId};

impl ChangesetService {
    /// Rejects one Pending item, or every Pending item when `index` is `None`. User-only.
    ///
    /// # Errors
    /// Unknown changeset, non-Pending index, or storage failures.
    pub async fn reject(
        &self,
        project: ProjectId,
        id: ChangesetId,
        index: Option<u16>,
    ) -> AppResult<Changeset> {
        let mut sheet = self.load_pending(project, id, index).await?;
        let now = self.deps.clock.now();
        for item_index in indices_where(&sheet, index, |item| {
            matches!(item.status(), ItemStatus::Pending)
        }) {
            sheet.mark(item_index, ItemStatus::Rejected, None, now)?;
            let kind = item_at(&sheet, item_index)?.kind();
            drop_rejected(&self.targets, project, kind).await?;
        }
        self.persist_announce(&sheet).await?;
        Ok(sheet)
    }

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
