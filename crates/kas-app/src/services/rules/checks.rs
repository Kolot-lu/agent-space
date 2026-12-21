//! Setting the checks that enforce a project rule.

use super::RulesService;
use super::types::RuleView;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult};
use kas_domain::{MemoryRecordId, ProjectId, RecordStatus, RuleCheck};

impl RulesService {
    /// Replaces the checks of an Active or Proposed rule.
    ///
    /// Duplicate references are dropped. Every file-backed path must be a tracked
    /// file of the project's primary repo.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the rule is not Active or Proposed, a
    /// path is not tracked, or a path is given and the project has no repo.
    /// Returns [`AppError::NotFound`] when the project or rule is missing,
    /// [`AppError::Domain`] on invalid references, or port failures.
    pub async fn set_checks(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
        checks: Vec<RuleCheck>,
    ) -> AppResult<RuleView> {
        load_project(&self.deps, project).await?;
        let (record, mut meta) = self.load_rule(project, id).await?;
        if !matches!(
            record.status(),
            RecordStatus::Active | RecordStatus::Proposed
        ) {
            return Err(AppError::Validation(
                "only an active or proposed rule can change checks".into(),
            ));
        }
        meta.set_checks(dedupe_checks(checks))?;
        self.require_tracked_paths(project, meta.enforced_by())
            .await?;
        self.rules.save(&meta).await?;
        self.publish(project);
        Ok(RuleView { record, meta })
    }

    async fn require_tracked_paths(
        &self,
        project: ProjectId,
        checks: &[RuleCheck],
    ) -> AppResult<()> {
        let tracked = self
            .first_repo_files(project)
            .await?
            .map(|files| files.tracked);
        for check in checks {
            let Some(path) = check.path() else {
                continue;
            };
            let found = tracked
                .as_ref()
                .is_some_and(|files| files.iter().any(|(seen, _)| seen == path));
            if !found {
                return Err(AppError::Validation(format!("no tracked file {path}")));
            }
        }
        Ok(())
    }
}

fn dedupe_checks(checks: Vec<RuleCheck>) -> Vec<RuleCheck> {
    let mut unique = Vec::new();
    for mut check in checks {
        let reference = check.reference.trim().to_owned();
        check.reference = reference;
        if unique.iter().any(|seen| seen == &check) {
            continue;
        }
        unique.push(check);
    }
    unique
}
