//! Undo for a coordinator review batch.

use super::RulesService;
use super::review::{RuleDecision, RuleReviewResult};
use crate::ports::RuleBatchRow;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult};
use kas_domain::{ProjectId, RecordStatus};
use time::OffsetDateTime;

/// The newest coordinator batch of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleBatchInfo {
    /// Batch id to pass to [`RulesService::undo_batch`].
    pub id: String,
    /// When the batch was applied.
    pub at: OffsetDateTime,
    /// Rules approved by the batch.
    pub approved: u32,
    /// Rules rejected by the batch.
    pub rejected: u32,
    /// Rules still in the state the batch left them, so an undo would restore them.
    pub undoable: u32,
}

/// Result of an undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleUndoOutcome {
    /// Rules put back to Proposed.
    pub restored: u32,
    /// Rules changed again since the batch, left alone.
    pub skipped: u32,
}

impl RulesService {
    pub(super) async fn record_batch(
        &self,
        project: ProjectId,
        batch: &str,
        results: &[RuleReviewResult],
    ) -> AppResult<()> {
        let at = self.deps.clock.now();
        let rows: Vec<RuleBatchRow> = results
            .iter()
            .filter(|result| result.title.is_ok())
            .map(|result| RuleBatchRow {
                batch: batch.to_owned(),
                project,
                rule: result.review.rule,
                approved: result.review.decision == RuleDecision::Approve,
                at,
                undone: false,
            })
            .collect();
        if rows.is_empty() {
            return Ok(());
        }
        self.rules.save_batch(&rows).await
    }

    /// The newest coordinator batch, or `None` when there is none or it was undone.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for an unknown project, or port failures.
    pub async fn last_batch(&self, project: ProjectId) -> AppResult<Option<RuleBatchInfo>> {
        load_project(&self.deps, project).await?;
        let rows = self.rules.last_batch(project).await?;
        let Some(first) = rows.first() else {
            return Ok(None);
        };
        if rows.iter().all(|row| row.undone) {
            return Ok(None);
        }
        let mut undoable = 0;
        for row in &rows {
            if self.still_as_decided(project, row).await? {
                undoable += 1;
            }
        }
        let approved = rows.iter().filter(|row| row.approved).count();
        Ok(Some(RuleBatchInfo {
            id: first.batch.clone(),
            at: first.at,
            approved: u32::try_from(approved).unwrap_or(u32::MAX),
            rejected: u32::try_from(rows.len() - approved).unwrap_or(u32::MAX),
            undoable,
        }))
    }

    /// Puts every rule the batch decided and nobody changed since back to Proposed.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for an unknown project or batch, or port failures.
    pub async fn undo_batch(&self, project: ProjectId, batch: &str) -> AppResult<RuleUndoOutcome> {
        load_project(&self.deps, project).await?;
        let rows = self.rules.batch(project, batch).await?;
        if rows.is_empty() {
            return Err(AppError::NotFound {
                entity: "rule batch",
                id: batch.to_owned(),
            });
        }
        let (mut restored, mut skipped) = (0, 0);
        for row in &rows {
            if self.undo_row(project, row).await? {
                restored += 1;
            } else {
                skipped += 1;
            }
        }
        self.rules.mark_batch_undone(batch).await?;
        self.publish(project);
        Ok(RuleUndoOutcome { restored, skipped })
    }

    async fn still_as_decided(&self, project: ProjectId, row: &RuleBatchRow) -> AppResult<bool> {
        if row.undone {
            return Ok(false);
        }
        match self.load_rule(project, row.rule).await {
            Ok((record, _)) => Ok(record.status() == left_status(row)),
            Err(AppError::NotFound { .. }) => Ok(false),
            Err(err) => Err(err),
        }
    }

    async fn undo_row(&self, project: ProjectId, row: &RuleBatchRow) -> AppResult<bool> {
        if !self.still_as_decided(project, row).await? {
            return Ok(false);
        }
        let (mut record, _) = self.load_rule(project, row.rule).await?;
        if row.approved {
            record.retire()?;
        }
        record.reopen()?;
        self.persist_record(&record).await?;
        Ok(true)
    }
}

/// Status a rule has right after the batch decided it.
fn left_status(row: &RuleBatchRow) -> RecordStatus {
    if row.approved {
        RecordStatus::Active
    } else {
        RecordStatus::Retired
    }
}
