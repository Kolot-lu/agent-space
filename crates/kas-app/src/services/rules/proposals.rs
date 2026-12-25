//! In-place update of a rule that still waits for the user.

use super::RulesService;
use super::types::{RuleInput, RuleView};
use super::write::rewrite_fields;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult};
use kas_domain::{MemoryRecordId, ProjectId, RecordStatus};

impl RulesService {
    /// Replaces title, body, tags and scope of a Proposed rule. It stays Proposed.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the rule is missing, [`AppError::Validation`] when it
    /// is not Proposed, [`AppError::Domain`] on invalid fields, or port failures.
    pub async fn update_proposal(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
        input: RuleInput,
    ) -> AppResult<RuleView> {
        load_project(&self.deps, project).await?;
        let (record, mut meta) = self.load_rule(project, id).await?;
        if record.status() != RecordStatus::Proposed {
            return Err(AppError::Validation(
                "only a proposed rule can be updated".into(),
            ));
        }
        let record = rewrite_fields(&record, &input)?;
        meta.set_scope(input.scope);
        self.persist_record(&record).await?;
        self.rules.save(&meta).await?;
        self.publish(project);
        Ok(RuleView { record, meta })
    }
}
