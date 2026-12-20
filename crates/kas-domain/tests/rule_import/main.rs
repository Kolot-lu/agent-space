//! Split and render of AGENTS.md, CLAUDE.md and Cursor `.mdc` rule files.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fixture;
mod front_matter;
mod render;
mod split;

use kas_domain::RuleFileFormat;

#[test]
fn detect_matches_named_rule_files() {
    assert_eq!(
        RuleFileFormat::detect("AGENTS.md"),
        Some(RuleFileFormat::AgentsMd)
    );
    assert_eq!(
        RuleFileFormat::detect("docs/CLAUDE.md"),
        Some(RuleFileFormat::ClaudeMd)
    );
    assert_eq!(
        RuleFileFormat::detect(".cursor/rules/core.mdc"),
        Some(RuleFileFormat::CursorMdc)
    );
    assert_eq!(
        RuleFileFormat::detect("pkg/.cursor/rules/ui.mdc"),
        Some(RuleFileFormat::CursorMdc)
    );
    assert_eq!(RuleFileFormat::detect("agents.md"), None);
    assert_eq!(RuleFileFormat::detect("README.md"), None);
    assert_eq!(RuleFileFormat::detect(".cursor/rules/nested/x.mdc"), None);
}
