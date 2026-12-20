//! Rule import and export UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome, ProjectId, RuleFileFormat, RuleInput};

impl Handler {
    pub(super) async fn list_rule_import_sources(&self, project_id: ProjectId) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.rules.import_sources(id).await {
                Ok(sources) => Outcome::Success {
                    output: CommandOutput::RuleImportSources {
                        sources: sources.iter().map(mapping::rule_import_source).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn preview_rule_import(&self, project_id: ProjectId, path: String) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.rules.preview_import(id, &path).await {
                Ok(preview) => Outcome::Success {
                    output: CommandOutput::RuleImportPreview {
                        preview: mapping::rule_import_preview(&preview),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn import_rules(
        &self,
        project_id: ProjectId,
        rules: Vec<RuleInput>,
    ) -> Outcome {
        let mut inputs = Vec::with_capacity(rules.len());
        for rule in rules {
            match mapping::rule_input_in(rule) {
                Ok(input) => inputs.push(input),
                Err(error) => return Outcome::Failure { error },
            }
        }
        self.with_project_id(project_id, |id| async move {
            match self.rules.import(id, inputs).await {
                Ok(views) => Outcome::Success {
                    output: CommandOutput::Rules {
                        rules: views.iter().map(mapping::rule_view).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn export_rules(
        &self,
        project_id: ProjectId,
        format: RuleFileFormat,
    ) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.rules.export(id, mapping::rule_format_in(format)).await {
                Ok(files) => Outcome::Success {
                    output: CommandOutput::RuleExport {
                        files: files.iter().map(mapping::rule_export_file).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}
