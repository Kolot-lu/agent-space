//! Wire-format tests: template commands, outputs and payloads.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

fn summary() -> TemplateSummaryDto {
    TemplateSummaryDto {
        id: "starter-nextjs-app".into(),
        name: "Next.js app".into(),
        description: "Frontend and tests".into(),
        origin: TemplateOriginDto::Starter,
        imported_at: None,
        counts: TemplateCountsDto {
            roles: 3,
            rules: 5,
            mcp_servers: 2,
            skills: 1,
            autonomy: false,
        },
    }
}

#[test]
fn template_commands_have_their_documented_shapes() {
    assert_wire(&Command::ListTemplates, json!({ "type": "list_templates" }));
    assert_wire(
        &Command::GetTemplate {
            template: "t1".into(),
        },
        json!({ "type": "get_template", "template": "t1" }),
    );
    assert_wire(
        &Command::ImportTemplate {
            source: TemplateSourceDto::File {
                path: "/tmp/a.kastemplate".into(),
            },
        },
        json!({ "type": "import_template", "source": { "type": "file", "path": "/tmp/a.kastemplate" } }),
    );
    assert_wire(
        &Command::ImportTemplate {
            source: TemplateSourceDto::Git {
                url: "https://example.invalid/t.git".into(),
                path: Some("rust".into()),
            },
        },
        json!({ "type": "import_template", "source": {
            "type": "git", "url": "https://example.invalid/t.git", "path": "rust" } }),
    );
    assert_wire(
        &Command::ImportTemplate {
            source: TemplateSourceDto::Git {
                url: "https://example.invalid/t.git".into(),
                path: None,
            },
        },
        json!({ "type": "import_template", "source": {
            "type": "git", "url": "https://example.invalid/t.git" } }),
    );
    assert_wire(
        &Command::ExportProjectTemplate {
            project: ProjectId::new("p1"),
            name: "Mine".into(),
            description: "d".into(),
            path: "/tmp/mine.kastemplate".into(),
        },
        json!({ "type": "export_project_template", "project": "p1", "name": "Mine",
                "description": "d", "path": "/tmp/mine.kastemplate" }),
    );
    for (command, kind) in [
        (
            Command::PreviewTemplate {
                template: "t1".into(),
                project: ProjectId::new("p1"),
            },
            "preview_template",
        ),
        (
            Command::ApplyTemplate {
                template: "t1".into(),
                project: ProjectId::new("p1"),
            },
            "apply_template",
        ),
    ] {
        assert_wire(
            &command,
            json!({ "type": kind, "template": "t1", "project": "p1" }),
        );
    }
    assert_wire(
        &Command::RemoveTemplate {
            template: "t1".into(),
        },
        json!({ "type": "remove_template", "template": "t1" }),
    );
}

#[test]
fn only_list_get_and_preview_are_read_only() {
    let read_only: Vec<&str> = Command::CLASSES
        .iter()
        .filter(|(name, read)| *read && name.contains("Template"))
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(
        read_only,
        ["ListTemplates", "GetTemplate", "PreviewTemplate"]
    );
    let mutating: Vec<&str> = Command::CLASSES
        .iter()
        .filter(|(name, read)| !*read && name.contains("Template"))
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(
        mutating,
        [
            "ImportTemplate",
            "ExportProjectTemplate",
            "ApplyTemplate",
            "RemoveTemplate"
        ]
    );
}

#[test]
fn template_outputs_have_their_documented_shapes() {
    assert_wire(
        &CommandOutput::Templates {
            templates: vec![summary()],
        },
        json!({ "type": "templates", "templates": [{
            "id": "starter-nextjs-app", "name": "Next.js app", "description": "Frontend and tests",
            "origin": { "type": "starter" },
            "counts": { "roles": 3, "rules": 5, "mcp_servers": 2, "skills": 1, "autonomy": false }
        }] }),
    );
    let mut imported = summary();
    imported.id = "u1".into();
    imported.origin = TemplateOriginDto::Git {
        url: "https://example.invalid/t.git".into(),
        path: None,
    };
    imported.imported_at = Some(1_700_000_000);
    assert_wire(
        &CommandOutput::TemplateImported { template: imported },
        json!({ "type": "template_imported", "template": {
            "id": "u1", "name": "Next.js app", "description": "Frontend and tests",
            "origin": { "type": "git", "url": "https://example.invalid/t.git" },
            "imported_at": 1_700_000_000,
            "counts": { "roles": 3, "rules": 5, "mcp_servers": 2, "skills": 1, "autonomy": false }
        } }),
    );
    assert_wire(
        &CommandOutput::TemplateExported {
            path: "/tmp/mine.kastemplate".into(),
        },
        json!({ "type": "template_exported", "path": "/tmp/mine.kastemplate" }),
    );
}

#[test]
fn template_detail_preview_and_report_shapes() {
    assert_wire(
        &CommandOutput::Template {
            template: TemplateDto {
                summary: summary(),
                roles: vec![TemplateRoleDto {
                    name: "backend".into(),
                    provider: "claude".into(),
                    model: "sonnet".into(),
                    instructions: None,
                }],
                rules: vec![TemplateRuleDto {
                    title: "One rule".into(),
                    scope: "project".into(),
                }],
                mcp_servers: vec![TemplateServerDto {
                    name: "postgres".into(),
                    kind: "stdio".into(),
                    target: "npx -y server-postgres".into(),
                    secrets: vec!["DATABASE_URL".into()],
                }],
                skills: vec![TemplateSkillDto {
                    name: "ui-review".into(),
                    files: 1,
                }],
                autonomy: Some(TemplateAutonomyDto {
                    mode: "semi".into(),
                    max_consecutive_failures: 3,
                    reviewer: true,
                }),
            },
        },
        json!({ "type": "template", "template": {
            "summary": {
                "id": "starter-nextjs-app", "name": "Next.js app", "description": "Frontend and tests",
                "origin": { "type": "starter" },
                "counts": { "roles": 3, "rules": 5, "mcp_servers": 2, "skills": 1, "autonomy": false }
            },
            "roles": [{ "name": "backend", "provider": "claude", "model": "sonnet" }],
            "rules": [{ "title": "One rule", "scope": "project" }],
            "mcp_servers": [{ "name": "postgres", "kind": "stdio",
                "target": "npx -y server-postgres", "secrets": ["DATABASE_URL"] }],
            "skills": [{ "name": "ui-review", "files": 1 }],
            "autonomy": { "mode": "semi", "max_consecutive_failures": 3, "reviewer": true }
        } }),
    );
    assert_wire(
        &CommandOutput::TemplatePreview {
            preview: TemplatePreviewDto {
                changes: vec![
                    TemplateChangeDto {
                        op: TemplateChangeOpDto::Add,
                        kind: TemplateItemKindDto::McpServer,
                        label: "MCP server github".into(),
                        note: String::new(),
                    },
                    TemplateChangeDto {
                        op: TemplateChangeOpDto::Keep,
                        kind: TemplateItemKindDto::Role,
                        label: "Role tests".into(),
                        note: "conflict, current kept".into(),
                    },
                    TemplateChangeDto {
                        op: TemplateChangeOpDto::Same,
                        kind: TemplateItemKindDto::Skill,
                        label: "Skill ui-review".into(),
                        note: "already present".into(),
                    },
                ],
                added: 1,
                skipped: 2,
                missing_secrets: vec!["GITHUB_TOKEN".into()],
            },
        },
        json!({ "type": "template_preview", "preview": {
            "changes": [
                { "op": "add", "kind": "mcp_server", "label": "MCP server github", "note": "" },
                { "op": "keep", "kind": "role", "label": "Role tests", "note": "conflict, current kept" },
                { "op": "same", "kind": "skill", "label": "Skill ui-review", "note": "already present" }
            ],
            "added": 1, "skipped": 2, "missing_secrets": ["GITHUB_TOKEN"]
        } }),
    );
    assert_wire(
        &CommandOutput::TemplateApplied {
            report: TemplateApplyReportDto {
                changeset: Some("c1".into()),
                project: ProjectId::new("p1"),
                applied: 4,
                pending: 0,
                skipped: 2,
                failed: vec!["Role x: unknown model".into()],
                missing_secrets: vec![],
            },
        },
        json!({ "type": "template_applied", "report": {
            "changeset": "c1", "project": "p1", "applied": 4, "pending": 0, "skipped": 2,
            "failed": ["Role x: unknown model"], "missing_secrets": []
        } }),
    );
}
