//! Sample rule [`kas_protocol::Command`] values for the parity table.

use kas_protocol::{
    CheckKind, Command, MemoryRecordId, ProjectId as WireProjectId, RuleCheck, RuleFileFormat,
    RuleInput, RuleScope,
};

pub(super) fn rule_commands(project: &WireProjectId) -> Vec<Command> {
    let rule_id = MemoryRecordId::new("00000000-0000-0000-0000-000000000021");
    vec![
        Command::ListRules {
            project_id: project.clone(),
            statuses: Vec::new(),
            tag: None,
            scope: None,
        },
        Command::GetRule {
            project_id: project.clone(),
            rule_id: rule_id.clone(),
        },
        Command::AddRule {
            project_id: project.clone(),
            input: sample_input(),
        },
        Command::ApproveRule {
            project_id: project.clone(),
            rule_id: rule_id.clone(),
            edit: None,
        },
        Command::RejectRule {
            project_id: project.clone(),
            rule_id: rule_id.clone(),
            reason: None,
        },
        Command::RestoreRule {
            project_id: project.clone(),
            rule_id: rule_id.clone(),
        },
        Command::UndoRuleBatch {
            project_id: project.clone(),
            batch_id: "00000000-0000-0000-0000-000000000022".into(),
        },
        Command::GetLastRuleBatch {
            project_id: project.clone(),
        },
        Command::EditRule {
            project_id: project.clone(),
            rule_id: rule_id.clone(),
            input: sample_input(),
        },
        Command::RetireRule {
            project_id: project.clone(),
            rule_id: rule_id.clone(),
            reason: None,
        },
        Command::ConfirmRule {
            project_id: project.clone(),
            rule_id: rule_id.clone(),
        },
        Command::ListStaleRules {
            project_id: project.clone(),
        },
        Command::ListRuleConflicts {
            project_id: project.clone(),
        },
        Command::CheckRule {
            project_id: project.clone(),
            input: sample_input(),
            exclude: Some(rule_id.clone()),
        },
        Command::ListRuleImportSources {
            project_id: project.clone(),
        },
        Command::PreviewRuleImport {
            project_id: project.clone(),
            path: "AGENTS.md".into(),
        },
        Command::ImportRules {
            project_id: project.clone(),
            rules: vec![sample_input()],
        },
        Command::ExportRules {
            project_id: project.clone(),
            format: RuleFileFormat::AgentsMd,
        },
        Command::SetRuleChecks {
            project_id: project.clone(),
            rule_id,
            checks: vec![RuleCheck {
                kind: CheckKind::Daemon,
                reference: "tests_pass".into(),
            }],
        },
    ]
}

fn sample_input() -> RuleInput {
    RuleInput {
        title: "Squash merges only".into(),
        body: "Use squash merges".into(),
        scope: RuleScope::Project,
        tags: Vec::new(),
        reason: None,
    }
}
