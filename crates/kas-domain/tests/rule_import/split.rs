//! Section split: one rule per heading section, filtered lines, source reference and cap.

use super::fixture::{CHECKLIST_MDC, SAMPLE};
use kas_domain::{
    ImportCandidate, RuleFileFormat, RuleGlob, RuleScope, rule_import_source, split_rule_file,
    split_rules,
};
use std::fmt::Write as _;

fn titles(found: &[ImportCandidate]) -> Vec<&str> {
    found.iter().map(|item| item.title.as_str()).collect()
}

#[test]
fn split_makes_one_rule_per_section_under_a_lone_title() {
    let found = split_rules(RuleFileFormat::AgentsMd, SAMPLE);
    assert_eq!(
        titles(&found),
        vec!["Project instruction file", "Git workflow", "Code"]
    );
    let git = &found[1];
    for kept in [
        "Squash merges only",
        "Nested note stays inside the parent",
        "git merge --squash topic",
        "Star marker lists",
        "A second paragraph outside any list",
        "| col | skip |",
    ] {
        assert!(git.body.contains(kept), "{kept}: {}", git.body);
    }
    assert!(!git.body.contains("HTML comment"), "{}", git.body);
    assert!(!git.body.contains("@docs/extra.md"), "{}", git.body);
    let code = &found[2];
    assert!(code.body.contains("### Tests"), "{}", code.body);
    assert!(
        code.body.contains("Always run the crate tests"),
        "{}",
        code.body
    );
    assert!(found.iter().all(|item| item.tags.is_empty()));
    assert!(found.iter().all(|item| item.scope == RuleScope::Project));
    assert!(git.line > found[0].line && code.line > git.line);
    assert!(
        found
            .iter()
            .all(|item| rule_import_source(&item.body).is_none())
    );
}

#[test]
fn checklists_lead_ins_links_and_fragments_never_become_rules() {
    let source = ".cursor/rules/api-review.mdc";
    let found = split_rule_file(RuleFileFormat::CursorMdc, source, CHECKLIST_MDC);
    assert_eq!(titles(&found), vec!["Error handling", "Module layout"]);
    let glob = RuleScope::Glob(RuleGlob::new("src/**/*.ts").expect("glob"));
    assert!(found.iter().all(|item| item.scope == glob));
    let errors = &found[0];
    assert!(
        errors.body.contains("Return typed errors"),
        "{}",
        errors.body
    );
    assert!(errors.body.contains("Do this instead:"), "{}", errors.body);
    assert!(!errors.body.contains("PII minimized"), "{}", errors.body);
    assert!(!errors.body.contains("tmp/"), "{}", errors.body);
    assert_eq!(
        rule_import_source(&errors.body),
        Some(".cursor/rules/api-review.mdc § Error handling")
    );
    assert_eq!(
        rule_import_source(&found[1].body),
        Some(".cursor/rules/api-review.mdc § Module layout")
    );
}

#[test]
fn heading_less_files_become_one_rule_titled_by_description_or_name() {
    let described = "---\ndescription: Commit style\nalwaysApply: true\n---\n\
        - Use conventional commit subjects.\n- Keep one logical change per commit.\n";
    let found = split_rule_file(
        RuleFileFormat::CursorMdc,
        ".cursor/rules/git.mdc",
        described,
    );
    assert_eq!(titles(&found), vec!["Commit style"]);
    assert_eq!(found[0].scope, RuleScope::Project);
    assert!(
        found[0].body.contains("one logical change"),
        "{}",
        found[0].body
    );
    assert!(
        found[0].body.ends_with("Source: .cursor/rules/git.mdc"),
        "{}",
        found[0].body
    );

    let bare = "- Prefer small pure functions in the domain layer.\n";
    let named = split_rule_file(
        RuleFileFormat::CursorMdc,
        ".cursor/rules/code-style.mdc",
        bare,
    );
    assert_eq!(titles(&named), vec!["Code style"]);

    let plain = split_rules(
        RuleFileFormat::ClaudeMd,
        "Run the formatter before every commit.\n",
    );
    assert_eq!(
        titles(&plain),
        vec!["Run the formatter before every commit."]
    );

    let tiny = split_rules(
        RuleFileFormat::ClaudeMd,
        "# Art\n\nArt\n\n# Links\n\n- [guide](tmp/a.md)\n",
    );
    assert!(tiny.is_empty(), "{tiny:?}");
}

#[test]
fn long_sections_are_trimmed_with_the_source_kept() {
    let mut text = String::from("## Big section\n\n```\n");
    for index in 0..200 {
        let _ = writeln!(text, "line number {index} inside a long fenced example");
    }
    text.push_str("```\nClosing words that explain the rule here.\n");
    let found = split_rule_file(RuleFileFormat::ClaudeMd, "CLAUDE.md", &text);
    assert_eq!(found.len(), 1);
    let body = &found[0].body;
    assert!(body.chars().count() < 1700, "{}", body.chars().count());
    assert!(body.contains('…'), "{body}");
    assert_eq!(body.matches("```").count() % 2, 0, "{body}");
    assert_eq!(rule_import_source(body), Some("CLAUDE.md § Big section"));
}

#[test]
fn split_caps_at_two_hundred_sections() {
    let mut text = String::new();
    for index in 0..210 {
        let _ = writeln!(
            text,
            "## Section {index}\n\nKeep candidate number {index} with extra words.\n"
        );
    }
    let found = split_rules(RuleFileFormat::AgentsMd, &text);
    assert_eq!(found.len(), 200);
    assert_eq!(found[0].title, "Section 0");
    assert_eq!(found[199].title, "Section 199");
}
