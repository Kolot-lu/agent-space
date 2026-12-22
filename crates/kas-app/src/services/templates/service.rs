//! [`TemplateService`]: gallery, import and removal.

use super::format::TemplateDoc;
use super::source::{read_file, read_git};
use super::starters::{self, STARTER_PREFIX};
use super::types::{Template, TemplateCounts, TemplateOrigin, TemplateSource, TemplateSummary};
use crate::ports::{
    PlaceholderScrubber, RepoCloner, StoredSource, StoredTemplate, TemplateRepo, ToolingRepo,
};
use crate::services::{
    AutonomyService, ChangesetService, RulesService, SecretRedaction, SecretsService,
    SettingsService,
};
use crate::unix_secs::unix_now;
use crate::{AppError, AppResult, Deps};
use std::sync::Arc;

/// Everything the template service works through.
pub struct TemplateDeps {
    /// Shared application deps.
    pub deps: Deps,
    /// Imported templates.
    pub repo: Arc<dyn TemplateRepo>,
    /// Stored MCP servers and skills (read for export and preview).
    pub tooling: Arc<dyn ToolingRepo>,
    /// Rules of a project.
    pub rules: Arc<RulesService>,
    /// Role model overrides.
    pub settings: Arc<SettingsService>,
    /// Autonomy policy.
    pub autonomy: Arc<AutonomyService>,
    /// Secret names and ids.
    pub secrets: Arc<SecretsService>,
    /// Apply goes through changesets so Undo works.
    pub changesets: Arc<ChangesetService>,
    /// Clones git sources.
    pub cloner: Arc<dyn RepoCloner>,
    /// The archive's placeholder rewriting.
    pub scrubber: Arc<dyn PlaceholderScrubber>,
    /// Masks known secret values, when the daemon installed it.
    pub redaction: Option<Arc<SecretRedaction>>,
}

/// Starter and imported templates, export of a project, and apply with a preview.
pub struct TemplateService {
    pub(super) d: TemplateDeps,
}

impl TemplateService {
    /// Builds the service.
    #[must_use]
    pub fn new(deps: TemplateDeps) -> Arc<Self> {
        Arc::new(Self { d: deps })
    }

    /// Starter templates first, then imported ones (newest first).
    ///
    /// # Errors
    /// Storage failures.
    pub async fn list(&self) -> AppResult<Vec<TemplateSummary>> {
        let mut out: Vec<TemplateSummary> = starters::all()?
            .into_iter()
            .map(|item| item.summary)
            .collect();
        for stored in self.d.repo.list().await? {
            out.push(summary_of(&stored, &parse_body(&stored)?));
        }
        Ok(out)
    }

    /// One template with its full content.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown id; storage failures.
    pub async fn get(&self, id: &str) -> AppResult<Template> {
        if let Some(starter) = starters::find(id)? {
            return Ok(starter);
        }
        let stored = self
            .d
            .repo
            .get(id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "template",
                id: id.to_owned(),
            })?;
        let doc = parse_body(&stored)?;
        Ok(Template {
            summary: summary_of(&stored, &doc),
            doc,
        })
    }

    /// Reads a template from a file or a git repository and stores it. Importing the same
    /// source again replaces the earlier copy.
    ///
    /// # Errors
    /// [`AppError::Validation`] for an unreadable, malformed or unsupported file;
    /// clone and storage failures.
    pub async fn import(&self, source: TemplateSource) -> AppResult<TemplateSummary> {
        let (doc, stored_source) = match source {
            TemplateSource::File { path } => {
                let doc = read_file(&path)?;
                let source = StoredSource::File {
                    path: path.display().to_string(),
                };
                (doc, source)
            }
            TemplateSource::Git { url, path } => {
                let url = url.trim().to_owned();
                let scratch = std::env::temp_dir()
                    .join(format!("kas-template-{}", self.d.deps.ids.next_uuid()));
                let doc = read_git(self.d.cloner.as_ref(), scratch, &url, path.as_deref()).await?;
                let path = path
                    .map(|value| value.trim().to_owned())
                    .filter(|value| !value.is_empty());
                (doc, StoredSource::Git { url, path })
            }
        };
        let id = self.existing_id(&stored_source).await?;
        let stored = StoredTemplate {
            id,
            name: doc.name.clone(),
            description: doc.description.clone(),
            source: stored_source,
            imported_at: unix_now(),
            body: String::from_utf8(doc.to_bytes()?)
                .map_err(|err| AppError::Runtime(format!("encode template: {err}")))?,
        };
        self.d.repo.save(&stored).await?;
        Ok(summary_of(&stored, &doc))
    }

    /// Deletes an imported template.
    ///
    /// # Errors
    /// [`AppError::Validation`] for a starter; [`AppError::NotFound`] for an unknown id.
    pub async fn remove(&self, id: &str) -> AppResult<()> {
        if id.starts_with(STARTER_PREFIX) {
            return Err(AppError::Validation(
                "Starter templates ship with the app and cannot be removed".to_owned(),
            ));
        }
        if self.d.repo.get(id).await?.is_none() {
            return Err(AppError::NotFound {
                entity: "template",
                id: id.to_owned(),
            });
        }
        self.d.repo.delete(id).await
    }

    async fn existing_id(&self, source: &StoredSource) -> AppResult<String> {
        let same = self
            .d
            .repo
            .list()
            .await?
            .into_iter()
            .find(|stored| &stored.source == source);
        Ok(same.map_or_else(
            || self.d.deps.ids.next_uuid().to_string(),
            |stored| stored.id,
        ))
    }
}

fn parse_body(stored: &StoredTemplate) -> AppResult<TemplateDoc> {
    TemplateDoc::parse(stored.body.as_bytes()).map_err(|err| {
        AppError::Runtime(format!(
            "stored template `{}` is unreadable: {err}",
            stored.name
        ))
    })
}

fn summary_of(stored: &StoredTemplate, doc: &TemplateDoc) -> TemplateSummary {
    TemplateSummary {
        id: stored.id.clone(),
        name: stored.name.clone(),
        description: stored.description.clone(),
        origin: TemplateOrigin::Imported(stored.source.clone()),
        imported_at: Some(stored.imported_at),
        counts: TemplateCounts::of(doc),
    }
}
