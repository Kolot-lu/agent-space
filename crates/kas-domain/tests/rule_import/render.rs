//! Render of markdown and `.mdc` rule files, including round trip.

use kas_domain::{
    PlanNodeId, RoleName, RuleFileFormat, RuleGlob, RuleScope, render_rules, split_rules,
};
use std::collections::HashMap;
use uuid::Uuid;

#[test]
fn render_markdown_groups_and_empty_input() {
    let empty = render_rules(RuleFileFormat::AgentsMd, &[], &HashMap::new());
    assert_eq!(empty.len(), 1);
    assert_eq!(empty[0].path, "AGENTS.md");
    assert_eq!(empty[0].content, "# Project rules\nNo active rules.\n");

    let node = PlanNodeId::from_uuid(Uuid::from_u128(9));
    let rules = vec![
        (
            "Role later".into(),
            "Role later".into(),
            RuleScope::Role(RoleName::new("core").expect("role")),
        ),
        (
            "Whole first".into(),
            "Details stay indented under the title.".into(),
            RuleScope::Project,
        ),
        (
            "Glob last".into(),
            "Glob last".into(),
            RuleScope::Glob(RuleGlob::new("src/**").expect("glob")),
        ),
        (
            "Module mid".into(),
            "Module mid".into(),
            RuleScope::Module(node),
        ),
    ];
    let mut names = HashMap::new();
    names.insert(node, "Memory store".into());
    let files = render_rules(RuleFileFormat::ClaudeMd, &rules, &names);
    assert_eq!(files[0].path, "CLAUDE.md");
    let content = &files[0].content;
    let whole = content.find("## Whole project").expect("project");
    let role = content.find("## Role: core").expect("role");
    let module = content.find("## Module: Memory store").expect("module");
    let glob = content.find("## Files: `src/**`").expect("glob");
    assert!(whole < role && role < module && module < glob, "{content}");
    assert!(
        content.contains("- Whole first\n  Details stay indented under the title.\n"),
        "{content}"
    );
    assert!(content.ends_with('\n'));
}

#[test]
fn render_mdc_files_front_matter_and_duplicate_slugs() {
    let rules = vec![
        (
            "Project rule text here".into(),
            "Project rule text here".into(),
            RuleScope::Project,
        ),
        (
            "Glob rule text here now".into(),
            "Glob rule text here now".into(),
            RuleScope::Glob(RuleGlob::new("src/**").expect("glob")),
        ),
        (
            "Other glob rule text here".into(),
            "Other glob rule text here".into(),
            RuleScope::Glob(RuleGlob::new("src/*").expect("glob")),
        ),
    ];
    let files = render_rules(RuleFileFormat::CursorMdc, &rules, &HashMap::new());
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    assert!(paths.contains(&".cursor/rules/project.mdc"), "{paths:?}");
    assert!(
        paths.iter().any(|path| path.contains("files-src")),
        "{paths:?}"
    );
    let project = files
        .iter()
        .find(|file| file.path.ends_with("project.mdc"))
        .expect("project");
    assert!(
        project.content.contains("alwaysApply: true"),
        "{}",
        project.content
    );
    assert!(
        project.content.contains("description: Whole project"),
        "{}",
        project.content
    );
    let glob = files
        .iter()
        .find(|file| file.content.contains("globs: src/**"))
        .expect("glob file");
    assert!(
        glob.content.contains("alwaysApply: false"),
        "{}",
        glob.content
    );
    let empty = render_rules(RuleFileFormat::CursorMdc, &[], &HashMap::new());
    assert_eq!(empty.len(), 1);
    assert!(empty[0].content.contains("No active rules."));
}

#[test]
fn render_then_split_keeps_groups_as_rules_with_their_scope() {
    let glob = RuleScope::Glob(RuleGlob::new("crates/**/*.rs").expect("glob"));
    let rules = vec![
        (
            "Squash merges only".into(),
            "Use squash merges for every topic branch.".into(),
            RuleScope::Project,
        ),
        (
            "No unwrap in library crates".into(),
            "Return a typed error instead of panicking.".into(),
            glob.clone(),
        ),
    ];
    let md = render_rules(RuleFileFormat::AgentsMd, &rules, &HashMap::new());
    let split_md = split_rules(RuleFileFormat::AgentsMd, &md[0].content);
    let md_titles: Vec<&str> = split_md.iter().map(|item| item.title.as_str()).collect();
    assert_eq!(
        md_titles,
        vec!["Whole project", "Files: `crates/**/*.rs`"],
        "{split_md:?}"
    );
    assert!(split_md[0].body.contains("Squash merges only"));
    assert!(split_md[1].body.contains("No unwrap in library crates"));
    assert!(split_md.iter().all(|item| item.scope == RuleScope::Project));

    let mdc = render_rules(RuleFileFormat::CursorMdc, &rules, &HashMap::new());
    let mut recovered = Vec::new();
    for file in &mdc {
        recovered.extend(split_rules(RuleFileFormat::CursorMdc, &file.content));
    }
    let project = recovered
        .iter()
        .find(|item| item.body.contains("Squash merges only"))
        .expect("project");
    assert_eq!(project.title, "Whole project");
    assert_eq!(project.scope, RuleScope::Project);
    let globbed = recovered
        .iter()
        .find(|item| item.body.contains("No unwrap in library crates"))
        .expect("glob");
    assert_eq!(globbed.scope, glob);
}
