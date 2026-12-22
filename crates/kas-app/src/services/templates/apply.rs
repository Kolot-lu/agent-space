//! Previewing and applying a template to a project.

use super::service::TemplateService;
use super::source::Scratch;
use super::types::{TemplateApplyReport, TemplatePreview};
use crate::AppResult;
use crate::services::lookup::load_project;
use kas_domain::{ChangeAuthor, ItemStatus, ProjectId};

impl TemplateService {
    /// What applying `template` to `project` would add, keep and skip. Writes nothing.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] for an unknown template or project; storage failures.
    pub async fn preview(&self, template: &str, project: ProjectId) -> AppResult<TemplatePreview> {
        load_project(&self.d.deps, project).await?;
        let template = self.get(template).await?;
        Ok(self.plan(&template.doc, project, None).await?.preview)
    }

    /// Applies the `Add` items of `template` as one changeset, through the owning services,
    /// so Undo works like any other change. Conflicts keep the current value and
    /// duplicates are skipped. Applied by the user every item takes effect; applied by an
    /// agent, the sensitive ones wait for approval and show up as `pending`.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] for an unknown template or project; storage failures.
    /// Items that fail to apply are listed in the report, not returned as an error.
    pub async fn apply(
        &self,
        template: &str,
        project: ProjectId,
        author: ChangeAuthor,
    ) -> AppResult<TemplateApplyReport> {
        load_project(&self.d.deps, project).await?;
        let template = self.get(template).await?;
        // Staging folder for the skill files, removed when dropped.
        let stage = Scratch::new()?;
        let plan = self
            .plan(&template.doc, project, Some(stage.path()))
            .await?;
        let skipped = plan.preview.skipped();
        let mut report = TemplateApplyReport {
            changeset: None,
            applied: 0,
            pending: 0,
            skipped,
            failed: Vec::new(),
            missing_secrets: plan.preview.missing_secrets,
        };
        if plan.items.is_empty() {
            return Ok(report);
        }
        let (labels, kinds): (Vec<_>, Vec<_>) = plan.items.into_iter().unzip();
        let reason = format!("Apply template \"{}\"", template.doc.name);
        let sheet = self
            .d
            .changesets
            .propose(project, author, reason, kinds)
            .await?;
        report.changeset = Some(sheet.id());
        for (item, label) in sheet.items().iter().zip(labels) {
            match item.status() {
                ItemStatus::Applied => report.applied += 1,
                ItemStatus::Failed { error } => report.failed.push(format!("{label}: {error}")),
                _ => report.pending += 1,
            }
        }
        Ok(report)
    }
}
