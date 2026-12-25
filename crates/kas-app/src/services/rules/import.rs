//! Import candidates from tracked rule files and export active rules.

use super::RulesService;
use super::files::{listed_path, source_location};
use super::types::{ImportPreview, ImportPreviewItem, ImportSource, RuleInput, RuleView};
use super::write::new_rule_record;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult};
use kas_domain::{
    ExportFile, PlanNodeId, ProjectId, RecordStatus, RuleFileFormat, RuleMeta, RuleSource, Sender,
    render_rules, split_rule_file,
};
use std::collections::HashMap;

/// Maximum bytes read from one import source.
const IMPORT_FILE_MAX_BYTES: u64 = 256 * 1024;
/// Inclusive bounds on one import batch.
const IMPORT_BATCH_MIN: usize = 1;
const IMPORT_BATCH_MAX: usize = 200;

impl RulesService {
    /// Tracked files of every repo whose path [`RuleFileFormat::detect`]s, sorted by listed path.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for an unknown project, or port failures.
    pub async fn import_sources(&self, project: ProjectId) -> AppResult<Vec<ImportSource>> {
        let (loaded, repos) = self.all_repo_files(project).await?;
        let mut sources = Vec::new();
        for repo in &repos {
            for (path, _) in &repo.tracked {
                let Some(format) = RuleFileFormat::detect(path) else {
                    continue;
                };
                let lines = match self
                    .memory
                    .files
                    .read(&repo.root, path, IMPORT_FILE_MAX_BYTES)
                    .await?
                {
                    Some(text) => u32::try_from(text.lines().count()).unwrap_or(u32::MAX),
                    None => 0,
                };
                sources.push(ImportSource {
                    path: listed_path(&loaded, repo.repo, path),
                    format,
                    lines,
                });
            }
        }
        sources.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(sources)
    }

    /// Splits one import source and attaches hygiene hits per candidate.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when `path` is not an import source or the file cannot
    /// be read, [`AppError::NotFound`] for an unknown project, or port failures.
    pub async fn preview_import(&self, project: ProjectId, path: &str) -> AppResult<ImportPreview> {
        let sources = self.import_sources(project).await?;
        let source = sources
            .into_iter()
            .find(|row| row.path == path)
            .ok_or_else(|| AppError::Validation("path is not an import source".into()))?;
        let (loaded, repos) = self.all_repo_files(project).await?;
        let (root, relative) = source_location(&loaded, &repos, path)
            .ok_or_else(|| AppError::Validation("path is not an import source".into()))?;
        let text = self
            .memory
            .files
            .read(root, &relative, IMPORT_FILE_MAX_BYTES)
            .await?
            .ok_or_else(|| AppError::Validation("file is binary, missing or too large".into()))?;
        let mut items = Vec::new();
        for candidate in split_rule_file(source.format, &source.path, &text) {
            let input = RuleInput {
                title: candidate.title.clone(),
                body: candidate.body.clone(),
                scope: candidate.scope.clone(),
                tags: candidate.tags.clone(),
                reason: None,
            };
            let issues = self.check(project, &input, None).await?;
            items.push(ImportPreviewItem { candidate, issues });
        }
        Ok(ImportPreview {
            path: source.path,
            format: source.format,
            items,
        })
    }

    /// Stores each input as an Active rule with source Import. Validates the whole batch first.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the batch size is outside 1..=200, domain errors
    /// on invalid fields, or port failures. Nothing is written when any item is invalid.
    pub async fn import(
        &self,
        project: ProjectId,
        rules: Vec<RuleInput>,
    ) -> AppResult<Vec<RuleView>> {
        load_project(&self.deps, project).await?;
        validate_batch(&rules)?;
        for input in &rules {
            new_rule_record(&self.deps, project, Sender::User, input, true, None)?;
            RuleMeta::new(
                kas_domain::MemoryRecordId::from_uuid(uuid::Uuid::nil()),
                input.scope.clone(),
                RuleSource::Import,
                input.reason.clone(),
                Sender::User,
                Vec::new(),
            )?;
        }
        let mut views = Vec::with_capacity(rules.len());
        for input in rules {
            views.push(
                self.store_new(project, Sender::User, RuleSource::Import, input, true)
                    .await?,
            );
        }
        self.publish(project);
        Ok(views)
    }

    /// Renders Active rules in `format`. Module groups use plan titles when plans are loaded.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for an unknown project, or port failures.
    pub async fn export(
        &self,
        project: ProjectId,
        format: RuleFileFormat,
    ) -> AppResult<Vec<ExportFile>> {
        load_project(&self.deps, project).await?;
        let views = self.views_for(project, &[RecordStatus::Active]).await?;
        let names = self.module_names(project).await?;
        let rules: Vec<(String, String, kas_domain::RuleScope)> = views
            .iter()
            .map(|view| {
                (
                    view.record.title().to_owned(),
                    view.record.body().to_owned(),
                    view.meta.scope().clone(),
                )
            })
            .collect();
        Ok(render_rules(format, &rules, &names))
    }

    async fn module_names(&self, project: ProjectId) -> AppResult<HashMap<PlanNodeId, String>> {
        let Some(plans) = self.plans.as_deref() else {
            return Ok(HashMap::new());
        };
        Ok(plans
            .nodes(project)
            .await?
            .into_iter()
            .map(|node| (node.id(), node.title().to_owned()))
            .collect())
    }
}

fn validate_batch(rules: &[RuleInput]) -> AppResult<()> {
    if (IMPORT_BATCH_MIN..=IMPORT_BATCH_MAX).contains(&rules.len()) {
        Ok(())
    } else {
        Err(AppError::Validation(
            "import needs between 1 and 200 rules".into(),
        ))
    }
}
