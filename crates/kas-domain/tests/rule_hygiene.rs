//! Rule token, negation, overlap and pair classification.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_domain::{
    PlanNodeId, RoleName, RuleGlob, RuleIssueKind, RuleScope, classify_pair, has_negation,
    rule_tokens, scopes_overlap,
};
use uuid::Uuid;

fn role(name: &str) -> RuleScope {
    RuleScope::Role(RoleName::new(name).expect("role"))
}

fn glob(pattern: &str) -> RuleScope {
    RuleScope::Glob(RuleGlob::new(pattern).expect("glob"))
}

fn module(n: u128) -> RuleScope {
    RuleScope::Module(PlanNodeId::from_uuid(Uuid::from_u128(n)))
}

#[test]
fn tokens_normalise_and_drop_stopwords_and_negation() {
    let tokens = rule_tokens("Never use THE squash merges!");
    assert_eq!(
        tokens.into_iter().collect::<Vec<_>>(),
        vec!["merges".to_owned(), "squash".to_owned(), "use".to_owned()]
    );
    assert!(rule_tokens("a I").is_empty());
}

#[test]
fn negation_table() {
    let yes = [
        "never squash",
        "do not squash",
        "must not squash",
        "don't squash",
        "avoid squash",
        "without squash",
        "no squash",
        "Not squash",
    ];
    for text in yes {
        assert!(has_negation(text), "{text}");
    }
    let no = [
        "use squash merges",
        "note the merge",
        "none of this",
        "nothing here",
        "knowledge",
    ];
    for text in no {
        assert!(!has_negation(text), "{text}");
    }
}

#[test]
fn overlap_table() {
    assert!(scopes_overlap(&RuleScope::Project, &role("core")));
    assert!(scopes_overlap(&role("core"), &RuleScope::Project));
    assert!(scopes_overlap(&role("core"), &role("core")));
    assert!(!scopes_overlap(&role("core"), &role("ui")));
    assert!(!scopes_overlap(&role("core"), &glob("src/**")));
    assert!(scopes_overlap(&glob("src/**"), &glob("src/**")));
    assert!(!scopes_overlap(&glob("src/**"), &glob("app/**")));
    assert!(scopes_overlap(&module(1), &module(1)));
    assert!(!scopes_overlap(&module(1), &module(2)));
}

#[test]
fn classify_duplicate_conflict_and_none() {
    let project = RuleScope::Project;
    let dup = classify_pair(
        "Use squash merges only",
        &project,
        "Use squash merges only please",
        &project,
    );
    assert_eq!(dup.map(|hit| hit.0), Some(RuleIssueKind::Duplicate));

    let conflict = classify_pair(
        "Use squash merges",
        &project,
        "Never use squash merges",
        &project,
    );
    assert_eq!(conflict.map(|hit| hit.0), Some(RuleIssueKind::Conflict));
    assert_eq!(conflict.map(|hit| hit.1), Some(1.0));

    assert_eq!(
        classify_pair("Use squash merges", &project, "Write unit tests", &project),
        None
    );
    assert_eq!(
        classify_pair(
            "Use squash merges",
            &role("core"),
            "Use squash merges",
            &role("ui"),
        ),
        None
    );
}

#[test]
fn similarity_is_rounded_to_two_decimals() {
    let hit = classify_pair(
        "alpha beta gamma",
        &RuleScope::Project,
        "alpha beta",
        &RuleScope::Project,
    );
    assert_eq!(hit, Some((RuleIssueKind::Duplicate, 0.67)));
}
