//! Shared fixtures for changeset tests.

use super::{ChangeAuthor, ChangeKind, Changeset};
use crate::{
    AutonomyMode, AutonomyPolicy, Budget, ChangesetId, ModelChoice, ModelId, ProjectId, ProviderId,
    RepoId, RoleName, RuleInput, RuleScope, SecretEnv, SecretImportItem, SecretName,
};
use std::path::PathBuf;
use time::OffsetDateTime;
use uuid::Uuid;

pub(super) fn id(n: u128) -> ChangesetId {
    ChangesetId::from_uuid(Uuid::from_u128(n))
}

pub(super) fn project() -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(1))
}

pub(super) fn role() -> RoleName {
    RoleName::new("core").expect("role")
}

pub(super) fn model() -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new("cursor").expect("provider"),
        model: ModelId::new("sonnet").expect("model"),
        reasoning_effort: None,
    }
}

pub(super) fn rule_input() -> RuleInput {
    RuleInput {
        title: "Keep tests green".into(),
        body: "Run the suite".into(),
        scope: RuleScope::Project,
        tags: vec!["core".into()],
        reason: Some("onboarding".into()),
    }
}

pub(super) fn policy(
    mode: AutonomyMode,
    failures: u8,
    tokens: Option<u64>,
    minutes: Option<u32>,
) -> AutonomyPolicy {
    AutonomyPolicy::new(
        mode,
        failures,
        Budget {
            max_tokens: tokens,
            max_minutes: minutes,
        },
    )
    .expect("policy")
}

pub(super) fn import_secrets() -> ChangeKind {
    ChangeKind::ImportSecrets {
        repo: RepoId::from_uuid(Uuid::from_u128(7)),
        relative: PathBuf::from("api/.env"),
        env: SecretEnv::default_env(),
        items: vec![SecretImportItem {
            name: SecretName::new("API_KEY").expect("name"),
            description: "token".into(),
        }],
        delete_source: false,
    }
}

pub(super) fn changeset(kinds: Vec<ChangeKind>, current: &AutonomyPolicy) -> Changeset {
    Changeset::new(
        id(9),
        project(),
        ChangeAuthor::User,
        "apply settings".into(),
        kinds,
        current,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("changeset")
}
