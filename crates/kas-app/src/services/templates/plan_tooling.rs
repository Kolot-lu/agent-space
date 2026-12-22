//! Planning MCP servers and skills.

use super::format::TemplateDoc;
use super::placeholder::{placeholder_names, server_input};
use super::plan::{Known, Plan};
use super::service::TemplateService;
use super::types::{ChangeOp, ItemKind};
use crate::{AppError, AppResult};
use kas_domain::{ChangeKind, ProjectId, RoleFilter, SkillInput, SkillSource};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

impl TemplateService {
    pub(super) async fn plan_servers(
        &self,
        plan: &mut Plan,
        doc: &TemplateDoc,
        project: ProjectId,
        known: &Known,
    ) -> AppResult<()> {
        let stored = self.d.tooling.list_servers(project).await?;
        for value in &doc.mcp_servers {
            let input = server_input(value, |name| {
                known
                    .secret_ids
                    .get(name)
                    .map(|id| json!({ "type": "secret", "id": id }))
            })?;
            let label = format!("MCP server {}", input.name());
            let existing = stored.iter().find(|server| server.name() == input.name());
            match existing {
                None => {
                    let missing = missing_for(value, known);
                    let note = if missing.is_empty() {
                        String::new()
                    } else {
                        format!("needs secret {}", missing.join(", "))
                    };
                    plan.add(
                        ItemKind::McpServer,
                        label,
                        &note,
                        Some(ChangeKind::AddMcpServer { input }),
                    );
                }
                Some(server) if same_endpoint(server.transport(), input.transport()) => {
                    plan.line(
                        ChangeOp::Same,
                        ItemKind::McpServer,
                        label,
                        "already present",
                    );
                }
                Some(_) => {
                    plan.line(
                        ChangeOp::Keep,
                        ItemKind::McpServer,
                        label,
                        "different config, current kept",
                    );
                }
            }
        }
        Ok(())
    }

    pub(super) async fn plan_skills(
        &self,
        plan: &mut Plan,
        doc: &TemplateDoc,
        project: ProjectId,
        stage: Option<&Path>,
    ) -> AppResult<()> {
        let mut present: BTreeSet<String> = BTreeSet::new();
        for scope in [None, Some(project)] {
            for skill in self.d.tooling.list_skills(scope).await? {
                present.insert(skill.name().to_string());
            }
        }
        for skill in &doc.skills {
            let label = format!("Skill {}", skill.name);
            if present.contains(skill.name.as_str()) {
                plan.line(ChangeOp::Same, ItemKind::Skill, label, "already present");
                continue;
            }
            let dir = stage.map(|root| root.join(skill.name.as_str()));
            if let Some(dir) = &dir {
                write_skill(dir, skill)?;
            }
            let source = SkillSource::Folder {
                path: dir.map_or_else(String::new, |dir| dir.display().to_string()),
            };
            let input = SkillInput::new(skill.name.clone(), source, RoleFilter::All)?;
            plan.add(
                ItemKind::Skill,
                label,
                "",
                Some(ChangeKind::AddSkill { input }),
            );
        }
        Ok(())
    }
}

fn missing_for(value: &Value, known: &Known) -> Vec<String> {
    placeholder_names(value)
        .into_iter()
        .filter(|name| !known.secret_ids.contains_key(name))
        .collect()
}

fn same_endpoint(left: &kas_domain::McpTransport, right: &kas_domain::McpTransport) -> bool {
    use kas_domain::McpTransport::{Http, Stdio};
    match (left, right) {
        (
            Stdio {
                command: a,
                args: x,
                ..
            },
            Stdio {
                command: b,
                args: y,
                ..
            },
        ) => a == b && x == y,
        (Http { url: a, .. }, Http { url: b, .. }) => a == b,
        _ => false,
    }
}

fn write_skill(dir: &Path, skill: &super::format::TemplateSkill) -> AppResult<()> {
    for file in &skill.files {
        let target = dir.join(&file.path);
        let io =
            |err: std::io::Error| AppError::Runtime(format!("stage skill {}: {err}", skill.name));
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        std::fs::write(&target, &file.content).map_err(io)?;
    }
    Ok(())
}
