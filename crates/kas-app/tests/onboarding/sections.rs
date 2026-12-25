//! Onboarding imports whole rule-file sections with their scope and source, idempotently.

use super::support::{empty_findings, fixture, rule_file};
use super::{onboard_sheet, status_filter};
use kas_domain::{RecordStatus, RuleGlob, RuleScope, rule_import_source};

const API_MDC: &str = "\
---
description: API rules
globs: src/**/*.ts
alwaysApply: false
---
# API rules

## Review checklist

- [ ] PII minimized in responses
- [ ] Errors logged with request id

## Error handling

Return typed errors from every handler.
Do this instead:
- wrap failures in `ApiError` with a stable code
";

const CLAUDE: &str = "\
# Project guide

Intro text that explains how this project is organised for agents.

## Testing

- Run the scoped tests while you work.
- Run the whole suite once before you push.

## Art

Art
";

#[tokio::test]
async fn sections_become_rules_with_scope_and_source_and_rerun_is_idempotent() {
    let fx = fixture().await;
    fx.files
        .set_content(".cursor/rules/api.mdc", API_MDC.to_owned());
    fx.files.set_content("CLAUDE.md", CLAUDE.to_owned());
    let mut first = empty_findings(&fx.path_a);
    first.rule_files = vec![rule_file(".cursor/rules/api.mdc"), rule_file("CLAUDE.md")];
    fx.detector.insert(fx.path_a.clone(), first);
    fx.detector
        .insert(fx.path_b.clone(), empty_findings(&fx.path_b));
    onboard_sheet(&fx).await;
    let mut proposed = fx
        .rules
        .list(fx.project, status_filter(RecordStatus::Proposed))
        .await
        .expect("list");
    proposed.sort_by(|left, right| left.record.title().cmp(right.record.title()));
    let titles: Vec<&str> = proposed.iter().map(|view| view.record.title()).collect();
    assert_eq!(titles, vec!["Error handling", "Project guide", "Testing"]);
    let errors = &proposed[0];
    assert_eq!(
        errors.meta.scope(),
        &RuleScope::Glob(RuleGlob::new("src/**/*.ts").expect("glob"))
    );
    let source = rule_import_source(errors.record.body()).expect("source");
    assert!(
        source.ends_with(".cursor/rules/api.mdc § Error handling"),
        "{source}"
    );
    assert!(!errors.record.body().contains("PII minimized"));
    assert_eq!(proposed[2].meta.scope(), &RuleScope::Project);

    onboard_sheet(&fx).await;
    let again = fx
        .rules
        .list(fx.project, status_filter(RecordStatus::Proposed))
        .await
        .expect("list again");
    assert_eq!(again.len(), 3);
    let last = fx.notes.recorded().last().cloned().expect("note");
    assert!(last.1.contains("0 rules proposed"), "{}", last.1);
    assert!(last.1.contains("3 rules already known"), "{}", last.1);
}
