//! Round-trip checks for rule command outputs.

use super::samples::{
    OTHER, RULE, assert_out, history_json, sample_history, sample_view, view_json,
};
use kas_protocol::{
    CommandOutput, MemoryRecordId, RuleExportFile, RuleFileFormat, RuleImportCandidate,
    RuleImportPreview, RuleImportSource, RuleIssue, RuleIssueKind, RulePairIssue, RuleScope,
    StaleReason, StaleRule,
};
use serde_json::json;

#[test]
fn rule_outputs_round_trip() {
    let view = sample_view(RuleScope::Project);
    let view_json = view_json(&json!({ "type": "project" }));
    assert_out(
        1,
        CommandOutput::Rules {
            rules: vec![view.clone()],
        },
        &json!({ "type": "rules", "rules": [view_json.clone()] }),
    );
    assert_out(
        2,
        CommandOutput::Rule {
            rule: view.clone(),
            history: sample_history(),
        },
        &json!({
            "type": "rule",
            "rule": view_json.clone(),
            "history": history_json()
        }),
    );
    assert_out(
        3,
        CommandOutput::StaleRules {
            rules: vec![StaleRule {
                id: MemoryRecordId::new(RULE),
                title: "Squash merges only".into(),
                reasons: vec![
                    StaleReason::Unmatched { weeks: 9 },
                    StaleReason::Unconfirmed { weeks: 9 },
                    StaleReason::DeadCheck {
                        value: "clippy.toml".into(),
                    },
                ],
            }],
        },
        &json!({
            "type": "stale_rules",
            "rules": [{
                "id": RULE,
                "title": "Squash merges only",
                "reasons": [
                    { "type": "unmatched", "weeks": 9 },
                    { "type": "unconfirmed", "weeks": 9 },
                    { "type": "dead_check", "value": "clippy.toml" }
                ]
            }]
        }),
    );
    assert_out(
        4,
        CommandOutput::RuleConflicts {
            pairs: vec![RulePairIssue {
                kind: RuleIssueKind::Conflict,
                a: view.clone(),
                b: sample_view(RuleScope::Role {
                    value: "core".into(),
                }),
                similarity: 0.5,
            }],
        },
        &json!({
            "type": "rule_conflicts",
            "pairs": [{
                "kind": "conflict",
                "a": view_json.clone(),
                "b": view_json_role(),
                "similarity": 0.5
            }]
        }),
    );
    assert_out(
        5,
        CommandOutput::RuleIssues {
            issues: vec![RuleIssue {
                kind: RuleIssueKind::Duplicate,
                other: MemoryRecordId::new(OTHER),
                other_title: "Always run clippy".into(),
                similarity: 0.75,
            }],
        },
        &json!({
            "type": "rule_issues",
            "issues": [{
                "kind": "duplicate",
                "other": OTHER,
                "other_title": "Always run clippy",
                "similarity": 0.75
            }]
        }),
    );
}

fn view_json_role() -> serde_json::Value {
    view_json(&json!({ "type": "role", "value": "core" }))
}

#[test]
fn rule_view_round_trips_module_and_glob_scopes() {
    super::samples::assert_out(
        6,
        CommandOutput::Rules {
            rules: vec![
                sample_view(super::samples::module_scope()),
                sample_view(RuleScope::Glob {
                    value: "crates/**/*.rs".into(),
                }),
            ],
        },
        &json!({
            "type": "rules",
            "rules": [
                view_json(&json!({ "type": "module", "value": super::samples::NODE })),
                view_json(&json!({ "type": "glob", "value": "crates/**/*.rs" }))
            ]
        }),
    );
    assert_out(
        7,
        CommandOutput::RuleImportSources {
            sources: vec![RuleImportSource {
                path: "AGENTS.md".into(),
                format: RuleFileFormat::AgentsMd,
                lines: 12,
            }],
        },
        &json!({
            "type": "rule_import_sources",
            "sources": [{
                "path": "AGENTS.md",
                "format": "agents_md",
                "lines": 12
            }]
        }),
    );
    assert_out(
        8,
        CommandOutput::RuleImportPreview {
            preview: RuleImportPreview {
                path: "AGENTS.md".into(),
                format: RuleFileFormat::AgentsMd,
                candidates: vec![RuleImportCandidate {
                    title: "Squash merges only".into(),
                    body: "Use squash merges".into(),
                    scope: RuleScope::Project,
                    tags: vec!["git".into()],
                    line: 3,
                    issues: Vec::new(),
                }],
            },
        },
        &json!({
            "type": "rule_import_preview",
            "preview": {
                "path": "AGENTS.md",
                "format": "agents_md",
                "candidates": [{
                    "title": "Squash merges only",
                    "body": "Use squash merges",
                    "scope": { "type": "project" },
                    "tags": ["git"],
                    "line": 3,
                    "issues": []
                }]
            }
        }),
    );
    assert_out(
        9,
        CommandOutput::RuleExport {
            files: vec![RuleExportFile {
                path: "AGENTS.md".into(),
                content: "# Project rules\nNo active rules.\n".into(),
            }],
        },
        &json!({
            "type": "rule_export",
            "files": [{
                "path": "AGENTS.md",
                "content": "# Project rules\nNo active rules.\n"
            }]
        }),
    );
}
