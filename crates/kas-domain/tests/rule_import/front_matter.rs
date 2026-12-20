//! `.mdc` front matter: one glob, several globs, `alwaysApply`, skipped `.md` matter.

use kas_domain::{RuleFileFormat, RuleGlob, RuleScope, split_rules};

#[test]
fn mdc_front_matter_sets_glob_or_project_scope() {
    let one = "\
---
globs: crates/**/*.rs
alwaysApply: false
---
- Keep generated files out of the crate sources.
";
    let found = split_rules(RuleFileFormat::CursorMdc, one);
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].scope,
        RuleScope::Glob(RuleGlob::new("crates/**/*.rs").expect("glob"))
    );

    let several = "\
---
globs:
  - crates/**/*.rs
  - app/src/**/*.ts
---
- Keep generated files out of the crate sources.
";
    let found = split_rules(RuleFileFormat::CursorMdc, several);
    assert_eq!(found[0].scope, RuleScope::Project);
    assert!(
        found[0]
            .body
            .ends_with("Applies to: crates/**/*.rs, app/src/**/*.ts"),
        "{}",
        found[0].body
    );

    let always = "\
---
globs: crates/**/*.rs
alwaysApply: true
---
- Keep generated files out of the crate sources.
";
    let found = split_rules(RuleFileFormat::CursorMdc, always);
    assert_eq!(found[0].scope, RuleScope::Project);

    let md = "\
---
globs: crates/**/*.rs
---
- Keep generated files out of the crate sources.
";
    let found = split_rules(RuleFileFormat::AgentsMd, md);
    assert_eq!(found[0].scope, RuleScope::Project);
}
