//! Exporting a project as a template. Secret values never reach the document.

use super::format::{
    SKILL_FILE_MAX_BYTES, TEMPLATE_EXTENSION, TEMPLATE_FORMAT, TemplateDoc, TemplateFile,
    TemplateRole, TemplateRule, TemplateSkill,
};
use super::service::TemplateService;
use crate::services::lookup::load_project;
use crate::services::{RuleFilter, project_skills_root};
use crate::{AppError, AppResult};
use kas_domain::{AutonomyPolicy, McpServerInput, ProjectId, Redactor, RuleScope};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MCP_FILE: &str = "mcp_servers.jsonl";
const DOC_FILE: &str = "template.json";
const MAX_SKILL_FILES: usize = 200;

impl TemplateService {
    /// Builds the template document of a project: role models, active rules, MCP servers,
    /// project skills with their text files, and a non-default autonomy policy. Secret
    /// values become `{"$secret": NAME}` placeholders through the archive's own rewriting.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown project; [`AppError::Validation`] for an
    /// invalid name; storage failures.
    pub async fn export_doc(
        &self,
        project: ProjectId,
        name: &str,
        description: &str,
    ) -> AppResult<TemplateDoc> {
        let loaded = load_project(&self.d.deps, project).await?;
        let redactor: Option<Arc<Redactor>> = match &self.d.redaction {
            Some(redaction) => Some(redaction.ensure(project).await?),
            None => None,
        };
        let names = self.secret_names(project).await?;
        let scrub = |file: &str, value: &mut Value| {
            self.d
                .scrubber
                .scrub(file, redactor.as_deref(), &names, value);
        };
        let mut mcp_servers = Vec::new();
        for server in self.d.tooling.list_servers(project).await? {
            let input = McpServerInput::new(
                server.name().clone(),
                server.transport().clone(),
                server.roles().clone(),
            )?;
            let mut value = to_value(&input)?;
            scrub(MCP_FILE, &mut value);
            mcp_servers.push(value);
        }
        let doc = TemplateDoc {
            format: TEMPLATE_FORMAT,
            name: name.trim().to_owned(),
            description: description.trim().to_owned(),
            roles: self.export_roles(project),
            rules: self.export_rules(project).await?,
            mcp_servers,
            skills: self.export_skills(project, loaded.root()).await?,
            autonomy: self.export_autonomy(project).await?,
        };
        doc.validate()?;
        let mut value = to_value(&doc)?;
        scrub(DOC_FILE, &mut value);
        let clean: TemplateDoc = serde_json::from_value(value)
            .map_err(|err| AppError::Runtime(format!("rewrite template: {err}")))?;
        clean.validate()?;
        Ok(clean)
    }

    /// Writes the project's template to `path` (adding `.kastemplate` when the name has no
    /// extension) and returns the final path. The file must not exist yet.
    ///
    /// # Errors
    /// As [`Self::export_doc`], plus [`AppError::Validation`] for an existing target.
    pub async fn export(
        &self,
        project: ProjectId,
        name: &str,
        description: &str,
        path: &Path,
    ) -> AppResult<PathBuf> {
        let mut target = path.to_path_buf();
        if target.extension().is_none() {
            target.set_extension(TEMPLATE_EXTENSION);
        }
        if target.exists() {
            return Err(AppError::Validation(format!(
                "{} already exists",
                target.display()
            )));
        }
        let bytes = self
            .export_doc(project, name, description)
            .await?
            .to_bytes()?;
        let mut part = target.as_os_str().to_owned();
        part.push(".part");
        let part = PathBuf::from(part);
        let io =
            |err: std::io::Error| AppError::Runtime(format!("write {}: {err}", target.display()));
        std::fs::write(&part, bytes).map_err(io)?;
        std::fs::rename(&part, &target).map_err(|err| {
            let _ = std::fs::remove_file(&part);
            io(err)
        })?;
        Ok(target)
    }

    fn export_roles(&self, project: ProjectId) -> Vec<TemplateRole> {
        self.d
            .settings
            .role_overrides(project)
            .into_iter()
            .map(|(name, choice)| TemplateRole {
                name,
                provider: choice.provider,
                model: choice.model,
                reasoning_effort: choice.reasoning_effort,
                instructions: None,
            })
            .collect()
    }

    async fn export_rules(&self, project: ProjectId) -> AppResult<Vec<TemplateRule>> {
        let filter = RuleFilter {
            statuses: Vec::new(),
            tag: None,
            scope: None,
        };
        let views = self.d.rules.list(project, filter).await?;
        Ok(views
            .into_iter()
            .map(|view| TemplateRule {
                title: view.record.title().to_owned(),
                body: view.record.body().to_owned(),
                scope: match view.meta.scope() {
                    RuleScope::Module(_) => "project".to_owned(),
                    other => other.to_string(),
                },
                tags: view.record.tags().to_vec(),
            })
            .collect())
    }

    async fn export_skills(
        &self,
        project: ProjectId,
        root: &Path,
    ) -> AppResult<Vec<TemplateSkill>> {
        let library = project_skills_root(root);
        let mut skills = Vec::new();
        for skill in self.d.tooling.list_skills(Some(project)).await? {
            let files = read_text_files(&library.join(skill.name().as_str()));
            if files.iter().any(|file| file.path == "SKILL.md") {
                skills.push(TemplateSkill {
                    name: skill.name().clone(),
                    files,
                });
            }
        }
        skills.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(skills)
    }

    async fn export_autonomy(&self, project: ProjectId) -> AppResult<Option<AutonomyPolicy>> {
        let policy = self.d.autonomy.get(project).await?.policy;
        Ok((policy != AutonomyPolicy::new_default()).then_some(policy))
    }

    /// Secret id → name for `project`.
    pub(super) async fn secret_names(
        &self,
        project: ProjectId,
    ) -> AppResult<BTreeMap<String, String>> {
        Ok(self
            .d
            .secrets
            .list(project, None, None)
            .await?
            .into_iter()
            .map(|secret| (secret.id().to_string(), secret.name().as_str().to_owned()))
            .collect())
    }
}

fn to_value<T: serde::Serialize>(value: &T) -> AppResult<Value> {
    serde_json::to_value(value).map_err(|err| AppError::Runtime(format!("encode template: {err}")))
}

/// Text files of a skill folder, small enough for a template. Binary, oversized and
/// hidden entries are skipped.
fn read_text_files(dir: &Path) -> Vec<TemplateFile> {
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<TemplateFile>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_SKILL_FILES || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            walk(root, &path, out);
        } else if kind.is_file()
            && let Ok(relative) = path.strip_prefix(root)
            && let Ok(content) = std::fs::read_to_string(&path)
            && content.len() <= SKILL_FILE_MAX_BYTES
        {
            let parts: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
            out.push(TemplateFile {
                path: parts.join("/"),
                content,
            });
        }
    }
}
