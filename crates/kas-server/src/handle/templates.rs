//! Project template commands: gallery, import, export, preview and apply.

use super::{Handler, done, failure};
use crate::mapping;
use kas_domain::ChangeAuthor;
use kas_protocol::{CommandOutput, Outcome, ProjectId, TemplateSourceDto};
use std::path::Path;

impl Handler {
    pub(super) async fn list_templates(&self) -> Outcome {
        match self.templates.list().await {
            Ok(list) => Outcome::Success {
                output: CommandOutput::Templates {
                    templates: list.iter().map(mapping::template_summary).collect(),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn get_template(&self, id: String) -> Outcome {
        match self.templates.get(&id).await {
            Ok(found) => Outcome::Success {
                output: CommandOutput::Template {
                    template: mapping::template(&found),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn import_template(&self, source: TemplateSourceDto) -> Outcome {
        match self
            .templates
            .import(mapping::template_source(source))
            .await
        {
            Ok(summary) => Outcome::Success {
                output: CommandOutput::TemplateImported {
                    template: mapping::template_summary(&summary),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn export_project_template(
        &self,
        project: ProjectId,
        name: String,
        description: String,
        path: String,
    ) -> Outcome {
        let id = match mapping::parse_project_id(&project) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        match self
            .templates
            .export(id, &name, &description, Path::new(&path))
            .await
        {
            Ok(written) => Outcome::Success {
                output: CommandOutput::TemplateExported {
                    path: written.display().to_string(),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn preview_template(&self, id: String, project: ProjectId) -> Outcome {
        let project = match mapping::parse_project_id(&project) {
            Ok(project) => project,
            Err(error) => return Outcome::Failure { error },
        };
        match self.templates.preview(&id, project).await {
            Ok(preview) => Outcome::Success {
                output: CommandOutput::TemplatePreview {
                    preview: mapping::preview(&preview),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn apply_template(&self, id: String, project: ProjectId) -> Outcome {
        let project = match mapping::parse_project_id(&project) {
            Ok(project) => project,
            Err(error) => return Outcome::Failure { error },
        };
        match self.templates.apply(&id, project, ChangeAuthor::User).await {
            Ok(report) => Outcome::Success {
                output: CommandOutput::TemplateApplied {
                    report: mapping::apply_report(project, &report),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn remove_template(&self, id: String) -> Outcome {
        match self.templates.remove(&id).await {
            Ok(()) => done(),
            Err(err) => failure(err),
        }
    }
}
