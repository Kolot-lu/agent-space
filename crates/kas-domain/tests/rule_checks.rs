//! Check-reference validation, path/daemon accessors and metadata limits.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_domain::{
    CheckKind, DaemonCheck, MemoryRecordId, RuleCheck, RuleMeta, RuleScope, RuleSource, Sender,
};
use uuid::Uuid;

fn check(kind: CheckKind, reference: &str) -> RuleCheck {
    RuleCheck {
        kind,
        reference: reference.into(),
    }
}

fn record() -> MemoryRecordId {
    MemoryRecordId::from_uuid(Uuid::from_u128(1))
}

#[test]
fn each_kind_accepts_and_rejects_references() {
    let cases: &[(CheckKind, &str, bool)] = &[
        (CheckKind::GitHook, "pre-commit", true),
        (CheckKind::GitHook, "commit-msg", true),
        (CheckKind::GitHook, "pre-push", true),
        (CheckKind::GitHook, "prepare-commit-msg", true),
        (CheckKind::GitHook, "post-merge", true),
        (CheckKind::GitHook, ".githooks/pre-commit", true),
        (CheckKind::GitHook, "hooks/../pre-commit", false),
        (CheckKind::GitHook, "/pre-commit", false),
        (CheckKind::GitHook, "", false),
        (CheckKind::GitHook, "   ", false),
        (CheckKind::LintConfig, "clippy.toml", true),
        (
            CheckKind::LintConfig,
            ".eslintrc.json#rules.no-console",
            true,
        ),
        (CheckKind::LintConfig, "clippy.toml#", false),
        (CheckKind::LintConfig, "../clippy.toml", false),
        (CheckKind::LintConfig, "/clippy.toml", false),
        (CheckKind::LintConfig, "", false),
        (CheckKind::CiStep, ".github/workflows/ci.yml#clippy", true),
        (CheckKind::CiStep, ".github/workflows/ci.yml", false),
        (CheckKind::CiStep, ".github/workflows/ci.yml#", false),
        (CheckKind::CiStep, "../ci.yml#clippy", false),
        (CheckKind::CiStep, "/ci.yml#clippy", false),
        (CheckKind::CiStep, "", false),
        (CheckKind::Daemon, "owned_paths_only", true),
        (CheckKind::Daemon, "tests_pass", true),
        (CheckKind::Daemon, "merge_setting", false),
        (CheckKind::Daemon, "", false),
        (CheckKind::Daemon, "/tests_pass", false),
        (CheckKind::Daemon, "tests_pass/../x", false),
    ];
    for (kind, reference, ok) in cases {
        let result = check(*kind, reference).validate();
        assert_eq!(result.is_ok(), *ok, "{kind:?} {reference:?} -> {result:?}");
    }
    let too_long = "a".repeat(201);
    assert!(check(CheckKind::LintConfig, &too_long).validate().is_err());
    assert!(
        check(CheckKind::LintConfig, &"a".repeat(200))
            .validate()
            .is_ok()
    );
}

#[test]
fn path_and_daemon_follow_the_kind() {
    assert_eq!(check(CheckKind::GitHook, "pre-commit").path(), None);
    assert_eq!(
        check(CheckKind::GitHook, ".githooks/pre-commit").path(),
        Some(".githooks/pre-commit")
    );
    assert_eq!(
        check(CheckKind::LintConfig, "clippy.toml").path(),
        Some("clippy.toml")
    );
    assert_eq!(
        check(CheckKind::LintConfig, ".eslintrc.json#rules.no-console").path(),
        Some(".eslintrc.json")
    );
    assert_eq!(
        check(CheckKind::CiStep, ".github/workflows/ci.yml#clippy").path(),
        Some(".github/workflows/ci.yml")
    );
    assert_eq!(check(CheckKind::Daemon, "tests_pass").path(), None);
    assert_eq!(
        check(CheckKind::Daemon, "tests_pass").daemon(),
        Some(DaemonCheck::TestsPass)
    );
    assert_eq!(
        check(CheckKind::Daemon, "owned_paths_only").daemon(),
        Some(DaemonCheck::OwnedPathsOnly)
    );
    assert_eq!(check(CheckKind::GitHook, "pre-commit").daemon(), None);
    assert_eq!(check(CheckKind::Daemon, "unknown").daemon(), None);
}

#[test]
fn daemon_check_text_round_trips() {
    for check in [DaemonCheck::OwnedPathsOnly, DaemonCheck::TestsPass] {
        let text = check.to_string();
        assert_eq!(text.parse::<DaemonCheck>().expect("parse"), check);
        let json = serde_json::to_value(check).expect("serialize");
        assert_eq!(json, serde_json::Value::String(text));
    }
    assert!("nope".parse::<DaemonCheck>().is_err());
}

#[test]
fn new_and_set_checks_reject_duplicates_and_overflow() {
    let duplicate = vec![
        check(CheckKind::Daemon, "tests_pass"),
        check(CheckKind::Daemon, "tests_pass"),
    ];
    assert!(
        RuleMeta::new(
            record(),
            RuleScope::Project,
            RuleSource::User,
            None,
            Sender::User,
            duplicate.clone(),
        )
        .is_err()
    );
    let mut meta = RuleMeta::new(
        record(),
        RuleScope::Project,
        RuleSource::User,
        None,
        Sender::User,
        Vec::new(),
    )
    .expect("meta");
    assert!(meta.set_checks(duplicate).is_err());
    let too_many: Vec<RuleCheck> = (0..11)
        .map(|index| check(CheckKind::LintConfig, &format!("file{index}.toml")))
        .collect();
    assert!(meta.set_checks(too_many).is_err());
    let ten: Vec<RuleCheck> = (0..10)
        .map(|index| check(CheckKind::LintConfig, &format!("file{index}.toml")))
        .collect();
    meta.set_checks(ten).expect("ten checks");
    assert_eq!(meta.enforced_by().len(), 10);
}

#[test]
fn restore_loads_a_now_invalid_reference() {
    let meta = RuleMeta::restore(
        record(),
        RuleScope::Project,
        RuleSource::User,
        None,
        Sender::User,
        vec![check(CheckKind::Daemon, "legacy-check")],
        None,
        None,
    )
    .expect("old data");
    assert_eq!(meta.enforced_by()[0].reference, "legacy-check");
}
