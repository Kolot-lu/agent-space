//! Serde round trip for onboarding findings.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_domain::test_support::abs_path;
use kas_domain::{
    CommandFound, CommandKind, EnvFileFound, EnvSkipReason, GitInfo, IconFormat, IconFound,
    McpConfigFound, PlanFileFound, RepoFindings, RuleFileFormat, RuleFileFound, SkillFound,
    StackItem, StackKind,
};
use std::path::PathBuf;

#[test]
fn repo_findings_round_trip_with_every_list_filled() {
    let findings = sample_findings();
    let json = serde_json::to_string(&findings).expect("encode");
    let back: RepoFindings = serde_json::from_str(&json).expect("decode");
    assert_eq!(back, findings);
    assert!(json.contains("\"java_kotlin\""));
    assert!(json.contains("\"format\""));
}

fn sample_findings() -> RepoFindings {
    RepoFindings {
        root: abs_path("onboarding-round-trip"),
        git: Some(GitInfo {
            default_branch: Some("main".into()),
            remotes: vec![("origin".into(), "https://example.test/org/repo.git".into())],
        }),
        stack: vec![StackItem {
            kind: StackKind::JavaKotlin,
            manifest: PathBuf::from("pom.xml"),
            name: Some("app".into()),
        }],
        rule_files: vec![RuleFileFound {
            path: PathBuf::from("AGENTS.md"),
            format: Some(RuleFileFormat::AgentsMd),
        }],
        env_files: vec![EnvFileFound {
            path: PathBuf::from(".env"),
            env: "default".into(),
            example: false,
            keys: vec!["API_TOKEN".into()],
            skipped_lines: 0,
            offered: true,
            skip_reason: Some(EnvSkipReason::AlreadyImported),
        }],
        mcp_configs: vec![McpConfigFound {
            path: PathBuf::from(".mcp.json"),
            servers: vec!["docs".into()],
        }],
        skills: vec![SkillFound {
            path: PathBuf::from("skills/review"),
            name: Some("review".into()),
            description: Some("Review a change".into()),
        }],
        plan_files: vec![PlanFileFound {
            path: PathBuf::from("ROADMAP.md"),
            score: 80,
            headings: 3,
            checkboxes: 2,
        }],
        commands: vec![CommandFound {
            kind: CommandKind::Format,
            command: "cargo fmt".into(),
            source: PathBuf::from("Cargo.toml"),
        }],
        icons: vec![IconFound {
            path: PathBuf::from("assets/logo.png"),
            format: IconFormat::Png,
            size: 2048,
        }],
        truncated: false,
    }
}
