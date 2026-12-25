//! Round-trip checks for rule commands, including all four scope kinds.

use super::samples::{
    NODE, OTHER, PROJECT, RULE, assert_cmd, input_json, module_scope, pid, rid, sample_input,
};
use kas_protocol::{CheckKind, Command, RecordStatus, RuleCheck, RuleFileFormat, RuleScope};
use serde_json::json;

#[test]
fn rule_commands_round_trip_all_scope_kinds() {
    assert_cmd(
        1,
        Command::ListRules {
            project_id: pid(),
            statuses: vec![RecordStatus::Active, RecordStatus::Proposed],
            tag: Some("git".into()),
            scope: Some(RuleScope::Project),
        },
        &json!({
            "type": "list_rules",
            "project_id": PROJECT,
            "statuses": ["active", "proposed"],
            "tag": "git",
            "scope": { "type": "project" }
        }),
    );
    assert_cmd(
        2,
        Command::GetRule {
            project_id: pid(),
            rule_id: rid(RULE),
        },
        &json!({
            "type": "get_rule", "project_id": PROJECT, "rule_id": RULE
        }),
    );
    assert_cmd(
        3,
        Command::AddRule {
            project_id: pid(),
            input: sample_input(RuleScope::Role {
                value: "core".into(),
            }),
        },
        &json!({
            "type": "add_rule",
            "project_id": PROJECT,
            "input": input_json(&json!({ "type": "role", "value": "core" }))
        }),
    );
    assert_cmd(
        4,
        Command::ApproveRule {
            project_id: pid(),
            rule_id: rid(RULE),
            edit: Some(sample_input(module_scope())),
        },
        &json!({
            "type": "approve_rule",
            "project_id": PROJECT,
            "rule_id": RULE,
            "edit": input_json(&json!({ "type": "module", "value": NODE }))
        }),
    );
    assert_cmd(
        5,
        Command::RejectRule {
            project_id: pid(),
            rule_id: rid(RULE),
            reason: Some("no".into()),
        },
        &json!({
            "type": "reject_rule",
            "project_id": PROJECT,
            "rule_id": RULE,
            "reason": "no"
        }),
    );
    assert_cmd(
        5,
        Command::RestoreRule {
            project_id: pid(),
            rule_id: rid(RULE),
        },
        &json!({
            "type": "restore_rule",
            "project_id": PROJECT,
            "rule_id": RULE
        }),
    );
    assert_cmd(
        5,
        Command::UndoRuleBatch {
            project_id: pid(),
            batch_id: "batch-1".into(),
        },
        &json!({
            "type": "undo_rule_batch",
            "project_id": PROJECT,
            "batch_id": "batch-1"
        }),
    );
    assert_cmd(
        5,
        Command::GetLastRuleBatch { project_id: pid() },
        &json!({ "type": "get_last_rule_batch", "project_id": PROJECT }),
    );
}

#[test]
fn rule_write_and_hygiene_commands_round_trip() {
    assert_cmd(
        6,
        Command::EditRule {
            project_id: pid(),
            rule_id: rid(RULE),
            input: sample_input(RuleScope::Glob {
                value: "crates/**/*.rs".into(),
            }),
        },
        &json!({
            "type": "edit_rule",
            "project_id": PROJECT,
            "rule_id": RULE,
            "input": input_json(&json!({ "type": "glob", "value": "crates/**/*.rs" }))
        }),
    );
    assert_cmd(
        7,
        Command::RetireRule {
            project_id: pid(),
            rule_id: rid(RULE),
            reason: None,
        },
        &json!({
            "type": "retire_rule", "project_id": PROJECT, "rule_id": RULE
        }),
    );
    assert_cmd(
        8,
        Command::ConfirmRule {
            project_id: pid(),
            rule_id: rid(RULE),
        },
        &json!({
            "type": "confirm_rule", "project_id": PROJECT, "rule_id": RULE
        }),
    );
    assert_cmd(
        9,
        Command::ListStaleRules { project_id: pid() },
        &json!({
            "type": "list_stale_rules", "project_id": PROJECT
        }),
    );
    assert_cmd(
        10,
        Command::ListRuleConflicts { project_id: pid() },
        &json!({
            "type": "list_rule_conflicts", "project_id": PROJECT
        }),
    );
    assert_cmd(
        11,
        Command::CheckRule {
            project_id: pid(),
            input: sample_input(RuleScope::Project),
            exclude: Some(rid(OTHER)),
        },
        &json!({
            "type": "check_rule",
            "project_id": PROJECT,
            "input": input_json(&json!({ "type": "project" })),
            "exclude": OTHER
        }),
    );
}

#[test]
fn rule_import_and_export_commands_round_trip() {
    assert_cmd(
        12,
        Command::ListRuleImportSources { project_id: pid() },
        &json!({
            "type": "list_rule_import_sources", "project_id": PROJECT
        }),
    );
    assert_cmd(
        13,
        Command::PreviewRuleImport {
            project_id: pid(),
            path: "AGENTS.md".into(),
        },
        &json!({
            "type": "preview_rule_import",
            "project_id": PROJECT,
            "path": "AGENTS.md"
        }),
    );
    assert_cmd(
        14,
        Command::ImportRules {
            project_id: pid(),
            rules: vec![sample_input(RuleScope::Project)],
        },
        &json!({
            "type": "import_rules",
            "project_id": PROJECT,
            "rules": [input_json(&json!({ "type": "project" }))]
        }),
    );
    assert_cmd(
        15,
        Command::ExportRules {
            project_id: pid(),
            format: RuleFileFormat::CursorMdc,
        },
        &json!({
            "type": "export_rules",
            "project_id": PROJECT,
            "format": "cursor_mdc"
        }),
    );
}

#[test]
fn set_rule_checks_round_trips() {
    assert_cmd(
        16,
        Command::SetRuleChecks {
            project_id: pid(),
            rule_id: rid(RULE),
            checks: vec![RuleCheck {
                kind: CheckKind::Daemon,
                reference: "tests_pass".into(),
            }],
        },
        &json!({
            "type": "set_rule_checks",
            "project_id": PROJECT,
            "rule_id": RULE,
            "checks": [{ "kind": "daemon", "reference": "tests_pass" }]
        }),
    );
}
