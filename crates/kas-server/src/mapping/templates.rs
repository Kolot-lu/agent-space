//! Project template types ↔ protocol DTOs.

use super::ids::project_id_out;
use kas_app::ports::StoredSource;
use kas_app::{
    ChangeOp, ItemKind, Template, TemplateApplyReport, TemplateChange, TemplateCounts, TemplateDoc,
    TemplateOrigin, TemplatePreview, TemplateSource, TemplateSummary,
};
use kas_domain::ProjectId;
use kas_protocol as wire;
use serde_json::Value;
use std::path::PathBuf;

/// Maps the wire source to the application source.
#[must_use]
pub(crate) fn template_source(source: wire::TemplateSourceDto) -> TemplateSource {
    match source {
        wire::TemplateSourceDto::File { path } => TemplateSource::File {
            path: PathBuf::from(path),
        },
        wire::TemplateSourceDto::Git { url, path } => TemplateSource::Git { url, path },
    }
}

fn origin_out(origin: &TemplateOrigin) -> wire::TemplateOriginDto {
    match origin {
        TemplateOrigin::Starter => wire::TemplateOriginDto::Starter,
        TemplateOrigin::Imported(StoredSource::File { path }) => {
            wire::TemplateOriginDto::File { path: path.clone() }
        }
        TemplateOrigin::Imported(StoredSource::Git { url, path }) => wire::TemplateOriginDto::Git {
            url: url.clone(),
            path: path.clone(),
        },
    }
}

fn counts_out(counts: TemplateCounts) -> wire::TemplateCountsDto {
    wire::TemplateCountsDto {
        roles: counts.roles,
        rules: counts.rules,
        mcp_servers: counts.mcp_servers,
        skills: counts.skills,
        autonomy: counts.autonomy,
    }
}

/// Maps a gallery card.
#[must_use]
pub(crate) fn template_summary(summary: &TemplateSummary) -> wire::TemplateSummaryDto {
    wire::TemplateSummaryDto {
        id: summary.id.clone(),
        name: summary.name.clone(),
        description: summary.description.clone(),
        origin: origin_out(&summary.origin),
        imported_at: summary.imported_at,
        counts: counts_out(summary.counts),
    }
}

fn collect_secrets(value: &Value, names: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(name)) = map.get("$secret") {
                if !names.contains(name) {
                    names.push(name.clone());
                }
                return;
            }
            map.values().for_each(|inner| collect_secrets(inner, names));
        }
        Value::Array(items) => items.iter().for_each(|inner| collect_secrets(inner, names)),
        _ => {}
    }
}

fn command_line(transport: &Value) -> String {
    let command = transport
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let args = transport.get("args").and_then(Value::as_array);
    std::iter::once(command)
        .chain(args.into_iter().flatten().filter_map(Value::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}

fn server_out(doc: &Value) -> wire::TemplateServerDto {
    let text = |key: &str| doc.get(key).and_then(Value::as_str).map(str::to_owned);
    let transport = doc.get("transport").unwrap_or(doc);
    let (kind, target) = match transport.get("url").and_then(Value::as_str) {
        Some(url) => ("http", url.to_owned()),
        None => ("stdio", command_line(transport)),
    };
    let mut secrets = Vec::new();
    collect_secrets(doc, &mut secrets);
    wire::TemplateServerDto {
        name: text("name").unwrap_or_default(),
        kind: kind.to_owned(),
        target,
        secrets,
    }
}

fn doc_out(doc: &TemplateDoc, summary: wire::TemplateSummaryDto) -> wire::TemplateDto {
    wire::TemplateDto {
        summary,
        roles: doc
            .roles
            .iter()
            .map(|role| wire::TemplateRoleDto {
                name: role.name.to_string(),
                provider: role.provider.to_string(),
                model: role.model.to_string(),
                instructions: role.instructions.clone(),
            })
            .collect(),
        rules: doc
            .rules
            .iter()
            .map(|rule| wire::TemplateRuleDto {
                title: rule.title.clone(),
                scope: rule.scope.clone(),
            })
            .collect(),
        mcp_servers: doc.mcp_servers.iter().map(server_out).collect(),
        skills: doc
            .skills
            .iter()
            .map(|skill| wire::TemplateSkillDto {
                name: skill.name.to_string(),
                files: u32::try_from(skill.files.len()).unwrap_or(u32::MAX),
            })
            .collect(),
        autonomy: doc
            .autonomy
            .as_ref()
            .map(|policy| wire::TemplateAutonomyDto {
                mode: format!("{:?}", policy.mode()).to_lowercase(),
                max_consecutive_failures: policy.max_consecutive_failures(),
                reviewer: policy.reviewer().enabled(),
            }),
    }
}

/// Maps a template with its content.
#[must_use]
pub(crate) fn template(template: &Template) -> wire::TemplateDto {
    doc_out(&template.doc, template_summary(&template.summary))
}

fn op_out(op: ChangeOp) -> wire::TemplateChangeOpDto {
    match op {
        ChangeOp::Add => wire::TemplateChangeOpDto::Add,
        ChangeOp::Keep => wire::TemplateChangeOpDto::Keep,
        ChangeOp::Same => wire::TemplateChangeOpDto::Same,
    }
}

fn kind_out(kind: ItemKind) -> wire::TemplateItemKindDto {
    match kind {
        ItemKind::Role => wire::TemplateItemKindDto::Role,
        ItemKind::Rule => wire::TemplateItemKindDto::Rule,
        ItemKind::McpServer => wire::TemplateItemKindDto::McpServer,
        ItemKind::Skill => wire::TemplateItemKindDto::Skill,
        ItemKind::Autonomy => wire::TemplateItemKindDto::Autonomy,
    }
}

fn change_out(change: &TemplateChange) -> wire::TemplateChangeDto {
    wire::TemplateChangeDto {
        op: op_out(change.op),
        kind: kind_out(change.kind),
        label: change.label.clone(),
        note: change.note.clone(),
    }
}

/// Maps an apply preview.
#[must_use]
pub(crate) fn preview(preview: &TemplatePreview) -> wire::TemplatePreviewDto {
    wire::TemplatePreviewDto {
        changes: preview.changes.iter().map(change_out).collect(),
        added: preview.added(),
        skipped: preview.skipped(),
        missing_secrets: preview.missing_secrets.clone(),
    }
}

/// Maps an apply report.
#[must_use]
pub(crate) fn apply_report(
    project: ProjectId,
    report: &TemplateApplyReport,
) -> wire::TemplateApplyReportDto {
    wire::TemplateApplyReportDto {
        changeset: report.changeset.map(|id| id.to_string()),
        project: project_id_out(project),
        applied: report.applied,
        pending: report.pending,
        skipped: report.skipped,
        failed: report.failed.clone(),
        missing_secrets: report.missing_secrets.clone(),
    }
}
