//! Rule scope, glob matching, apply check and record transitions.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_domain::test_support::abs_path;
use kas_domain::{
    CheckKind, DomainError, MemoryKind, MemoryRecord, MemoryRecordId, NewRecord, PlanNodeId,
    Project, ProjectId, ProjectName, RecordLink, RecordStatus, Repo, RepoId, RepoName, RoleName,
    RuleCheck, RuleGlob, RuleMeta, RuleScope, RuleSource, RuleTarget, Sender, rule_applies,
    rule_applies_in,
};
use time::OffsetDateTime;
use uuid::Uuid;

fn record_ids() -> (MemoryRecordId, ProjectId) {
    (
        MemoryRecordId::from_uuid(Uuid::from_u128(1)),
        ProjectId::from_uuid(Uuid::from_u128(2)),
    )
}

fn create(kind: MemoryKind) -> Result<MemoryRecord, DomainError> {
    let (id, project) = record_ids();
    MemoryRecord::new(
        id,
        project,
        Sender::User,
        NewRecord {
            kind,
            title: "No unwrap".into(),
            body: "body".into(),
            tags: vec!["core".into()],
            links: vec![RecordLink::Path("crates/kas-domain".into())],
        },
        OffsetDateTime::UNIX_EPOCH,
    )
}

fn node(n: u128) -> PlanNodeId {
    PlanNodeId::from_uuid(Uuid::from_u128(n))
}

fn role(name: &str) -> RoleName {
    RoleName::new(name).expect("role")
}

#[test]
fn scope_text_round_trip_and_rejects_bad_forms() {
    let module = node(9);
    let cases = [
        RuleScope::Project,
        RuleScope::Role(role("core")),
        RuleScope::Module(module),
        RuleScope::Glob(RuleGlob::new("src/**/*.rs").expect("glob")),
    ];
    for scope in cases {
        let text = scope.to_string();
        let parsed: RuleScope = text.parse().expect("round trip");
        assert_eq!(parsed, scope);
    }
    assert!("role:".parse::<RuleScope>().is_err());
    assert!("glob:/abs".parse::<RuleScope>().is_err());
    assert!("glob:a/../b".parse::<RuleScope>().is_err());
    assert!("glob:{a,b}".parse::<RuleScope>().is_err());
}

#[test]
fn glob_table() {
    let star_rs = RuleGlob::new("*.rs").expect("glob");
    assert!(star_rs.matches("main.rs"));
    assert!(!star_rs.matches("src/main.rs"));

    let nested = RuleGlob::new("src/**/*.rs").expect("glob");
    assert!(nested.matches("src/a.rs"));
    assert!(nested.matches("src/a/b/c.rs"));

    let tests = RuleGlob::new("crates/**/tests/*.rs").expect("glob");
    assert!(tests.matches("crates/tests/x.rs"));

    let folder = RuleGlob::new("app/").expect("glob");
    assert!(folder.matches("app/src/x.ts"));
    assert!(!folder.matches("apps/x"));

    let one = RuleGlob::new("?.md").expect("glob");
    assert!(one.matches("a.md"));
    assert!(!one.matches("ab.md"));
}

#[test]
fn rule_applies_table() {
    let core = role("core");
    let ui = role("ui");
    let leaf = node(3);
    let ancestor = node(1);
    let target = RuleTarget {
        role: Some(core.clone()),
        nodes: vec![leaf, ancestor],
        files: vec!["src/a.rs".into(), "README.md".into()],
    };

    assert!(rule_applies(&RuleScope::Project, &target));
    assert!(rule_applies(&RuleScope::Role(core), &target));
    assert!(!rule_applies(&RuleScope::Role(ui), &target));
    assert!(rule_applies(&RuleScope::Module(ancestor), &target));
    assert!(!rule_applies(&RuleScope::Module(node(8)), &target));
    assert!(rule_applies(
        &RuleScope::Glob(RuleGlob::new("src/**/*.rs").expect("glob")),
        &target
    ));
    assert!(!rule_applies(
        &RuleScope::Glob(RuleGlob::new("app/").expect("glob")),
        &target
    ));

    let no_role = RuleTarget {
        role: None,
        nodes: Vec::new(),
        files: Vec::new(),
    };
    assert!(!rule_applies(&RuleScope::Role(role("core")), &no_role));
}

#[test]
fn named_glob_stays_in_its_repo_and_plain_glob_matches_every_repo() {
    let project = two_repos();
    let backend = RuleTarget {
        role: None,
        nodes: Vec::new(),
        files: vec!["backend:src/lib.rs".into()],
    };
    let frontend = RuleTarget {
        role: None,
        nodes: Vec::new(),
        files: vec!["frontend:src/app.ts".into()],
    };
    let named = RuleScope::Glob(RuleGlob::new("backend:src/**").expect("glob"));
    let plain = RuleScope::Glob(RuleGlob::new("src/**").expect("glob"));
    assert!(rule_applies_in(&project, &named, &backend));
    assert!(!rule_applies_in(&project, &named, &frontend));
    assert!(rule_applies_in(&project, &plain, &backend));
    assert!(rule_applies_in(&project, &plain, &frontend));
}

fn two_repos() -> Project {
    let id = ProjectId::from_uuid(Uuid::from_u128(10));
    let mut project = Project::new(
        id,
        ProjectName::new("Demo").unwrap(),
        OffsetDateTime::UNIX_EPOCH,
    );
    project.set_root(abs_path("demo")).unwrap();
    project
        .set_repos(vec![
            named_repo(id, 1, "backend", "back"),
            named_repo(id, 2, "frontend", "front"),
        ])
        .unwrap();
    project
}

fn named_repo(project: ProjectId, n: u128, name: &str, folder: &str) -> Repo {
    Repo::new(
        RepoId::from_uuid(Uuid::from_u128(n)),
        project,
        RepoName::new(name).unwrap(),
        abs_path(folder),
        "main".into(),
        None,
        Vec::new(),
    )
    .unwrap()
}

#[test]
fn rule_activate_and_retire_transitions() {
    let mut rule = create(MemoryKind::Rule).expect("rule");
    assert_eq!(rule.status(), RecordStatus::Proposed);
    assert!(rule.activate().is_ok());
    assert_eq!(rule.status(), RecordStatus::Active);
    assert!(rule.is_live());
    assert_eq!(
        rule.activate(),
        Err(DomainError::InvalidTransition {
            machine: "memory_record",
            from: "active",
            command: "activate",
        })
    );
    assert!(rule.retire().is_ok());
    assert_eq!(rule.status(), RecordStatus::Retired);

    let mut proposed = create(MemoryKind::Rule).expect("rule");
    assert!(proposed.retire().is_ok());
    assert_eq!(proposed.status(), RecordStatus::Retired);

    let mut fact = create(MemoryKind::Fact).expect("fact");
    assert!(fact.activate().is_err());
}

#[test]
fn rule_meta_rejects_long_reason_and_too_many_checks() {
    let (id, _) = record_ids();
    let ok = RuleMeta::new(
        id,
        RuleScope::Project,
        RuleSource::User,
        Some("r".repeat(500)),
        Sender::User,
        Vec::new(),
    );
    assert!(ok.is_ok());

    let long = RuleMeta::new(
        id,
        RuleScope::Project,
        RuleSource::User,
        Some("r".repeat(501)),
        Sender::User,
        Vec::new(),
    );
    assert!(long.is_err());

    let checks: Vec<RuleCheck> = (0..11)
        .map(|i| RuleCheck {
            kind: CheckKind::Daemon,
            reference: format!("check-{i}"),
        })
        .collect();
    let too_many = RuleMeta::new(
        id,
        RuleScope::Project,
        RuleSource::User,
        None,
        Sender::User,
        checks,
    );
    assert!(too_many.is_err());
}
