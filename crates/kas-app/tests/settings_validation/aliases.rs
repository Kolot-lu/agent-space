//! Model aliases and efforts are resolved against the stored discovered catalogs.

use super::common::{catalog_connector, choice, project_id, role, sample_global};
use kas_app::testing::{FakeModelCatalogRepo, FakeSettingsRepo, RecordingEventBus};
use kas_app::{
    AppError, EventBus, ModelCatalogRepo, ModelOption, SettingsService, StoredModelCatalog,
};
use kas_domain::{ModelChoice, ModelDefaults, ModelId, ProviderId, ReasoningEffort};
use std::sync::Arc;
use time::OffsetDateTime;

const CLAUDE_EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];
const GROK: &str = "grok-4.7[context=256k,reasoning_effort=high,fast=true]";
const SOL_HIGH: &str = "gpt-6.2-sol[context=272k,reasoning=high,fast=false]";
const SOL_HIGH_FAST: &str = "gpt-6.2-sol[context=272k,reasoning=high,fast=true]";
const SOL_MEDIUM: &str = "gpt-6.2-sol[context=272k,reasoning=medium,fast=false]";

fn option(id: &str, name: Option<&str>, efforts: &[&str]) -> ModelOption {
    ModelOption {
        id: ModelId::new(id).expect("model"),
        display_name: name.map(str::to_owned),
        reasoning_efforts: efforts
            .iter()
            .map(|effort| ReasoningEffort::new(*effort).expect("effort"))
            .collect(),
    }
}

/// Discovered lists shaped like the recorded Claude and Cursor `session/new` catalogs.
async fn discovered_catalogs() -> Arc<FakeModelCatalogRepo> {
    let repo = Arc::new(FakeModelCatalogRepo::new());
    let catalogs = [
        (
            "claude",
            vec![
                option("default", Some("Default (recommended)"), CLAUDE_EFFORTS),
                option("opus", Some("Opus 5.5"), CLAUDE_EFFORTS),
                option("claude-opus-4-8", Some("Opus 4.8"), CLAUDE_EFFORTS),
            ],
        ),
        (
            "cursor",
            vec![
                option("default[]", Some("Auto"), &[]),
                option(GROK, None, &["high"]),
                option(SOL_HIGH, None, &["high"]),
                option(SOL_HIGH_FAST, None, &["high"]),
                option(SOL_MEDIUM, None, &["medium"]),
            ],
        ),
    ];
    for (provider, models) in catalogs {
        repo.save(&StoredModelCatalog {
            provider: ProviderId::new(provider).expect("provider"),
            models,
            provider_version: None,
            discovered_at: OffsetDateTime::UNIX_EPOCH,
        })
        .await
        .expect("save catalog");
    }
    repo
}

async fn service(with_catalogs: bool) -> SettingsService {
    let service = SettingsService::load(
        Arc::new(FakeSettingsRepo::new()),
        catalog_connector(),
        Arc::new(RecordingEventBus::new()) as Arc<dyn EventBus>,
        sample_global(),
    )
    .await
    .expect("load");
    if with_catalogs {
        service.with_model_catalogs(discovered_catalogs().await as Arc<dyn ModelCatalogRepo>)
    } else {
        service
    }
}

fn requested(provider: &str, model: &str, effort: Option<&str>) -> ModelChoice {
    let mut out = choice(provider, model);
    out.reasoning_effort = effort.map(|value| ReasoningEffort::new(value).expect("effort"));
    out
}

/// Sets a role to the requested choice; returns what was stored, or the validation message.
async fn store_role(
    service: &SettingsService,
    request: ModelChoice,
) -> Result<(String, Option<String>), String> {
    let project = project_id(40);
    match service
        .set_role_override(project, role("core"), Some(request))
        .await
    {
        Ok(()) => {
            let stored = service
                .role_override(project, &role("core"))
                .expect("stored");
            Ok((
                stored.model.as_str().to_owned(),
                stored.reasoning_effort.map(|e| e.as_str().to_owned()),
            ))
        }
        Err(AppError::Validation(message)) => Err(message),
        Err(other) => Err(format!("expected a validation error, got {other:?}")),
    }
}

#[tokio::test]
async fn resolves_aliases_and_efforts_against_discovered_catalogs() {
    type Case = (
        &'static str,
        &'static str,
        Option<&'static str>,
        Result<(&'static str, Option<&'static str>), &'static str>,
    );
    let cases: &[Case] = &[
        ("claude", "opus", Some("xhigh"), Ok(("opus", Some("xhigh")))),
        ("claude", "opus", Some("high"), Ok(("opus", Some("high")))),
        (
            "claude",
            "claude-opus-4-8",
            Some("max"),
            Ok(("claude-opus-4-8", Some("max"))),
        ),
        (
            "claude",
            "opus",
            Some("turbo"),
            Err(
                "unsupported reasoning effort `turbo` for model `opus`; allowed: low, medium, high, xhigh, max",
            ),
        ),
        ("cursor", "default", None, Ok(("default[]", None))),
        ("cursor", "default", Some("high"), Ok(("default[]", None))),
        ("cursor", "auto", None, Ok(("default[]", None))),
        ("cursor", "Auto", None, Ok(("default[]", None))),
        ("cursor", GROK, Some("high"), Ok((GROK, Some("high")))),
        ("cursor", "grok-4.7", None, Ok((GROK, None))),
        ("cursor", "grok-4.7", Some("high"), Ok((GROK, Some("high")))),
        (
            "cursor",
            "grok-4.7",
            Some("low"),
            Err(
                "unsupported reasoning effort `low` for model `grok-4.7[context=256k,reasoning_effort=high,fast=true]`; allowed: high",
            ),
        ),
        (
            "cursor",
            "gpt-6.2-sol",
            Some("medium"),
            Ok((SOL_MEDIUM, Some("medium"))),
        ),
        (
            "cursor",
            "gpt-6.2-sol",
            Some("high"),
            Err("matches several"),
        ),
        ("cursor", "gpt-6.2-sol", None, Err("matches several")),
        ("cursor", "grok", None, Err("did you mean `grok-4.7[")),
        (
            "cursor",
            "zzz",
            None,
            Err("unknown model `zzz` for provider `cursor`"),
        ),
    ];
    for (provider, model, effort, expected) in cases {
        let service = service(true).await;
        let got = store_role(&service, requested(provider, model, *effort)).await;
        let case = format!("{provider}/{model}/{effort:?}");
        match (expected, got) {
            (Ok((want_model, want_effort)), Ok((model, effort))) => {
                assert_eq!(model, *want_model, "{case}");
                assert_eq!(effort.as_deref(), *want_effort, "{case}");
            }
            (Err(fragment), Err(message)) => {
                assert!(message.contains(fragment), "{case}: {message}");
            }
            (expected, got) => panic!("{case}: expected {expected:?}, got {got:?}"),
        }
    }
}

#[tokio::test]
async fn ambiguous_alias_lists_the_variants() {
    let service = service(true).await;
    let message = store_role(&service, requested("cursor", "gpt-6.2-sol", Some("high")))
        .await
        .expect_err("ambiguous");
    assert!(message.contains(SOL_HIGH), "{message}");
    assert!(message.contains(SOL_HIGH_FAST), "{message}");
    assert!(!message.contains(SOL_MEDIUM), "{message}");
}

#[tokio::test]
async fn without_discovered_catalogs_only_the_connector_list_counts() {
    let service = service(false).await;
    let message = store_role(&service, requested("claude", "claude-opus-4-8", None))
        .await
        .expect_err("not in connector list");
    assert!(message.contains("unknown model"), "{message}");
}

#[tokio::test]
async fn project_defaults_store_canonical_ids() {
    let service = service(true).await;
    let project = project_id(41);
    service
        .set_project_defaults(
            project,
            Some(ModelDefaults {
                coordinator: requested("claude", "opus", Some("high")),
                worker: requested("cursor", "auto", Some("high")),
            }),
        )
        .await
        .expect("set");
    let stored = service.project_defaults(project).expect("stored");
    assert_eq!(
        stored.coordinator,
        requested("claude", "opus", Some("high"))
    );
    assert_eq!(stored.worker, requested("cursor", "default[]", None));
}

#[tokio::test]
async fn live_model_switch_is_checked_against_the_catalog() {
    let service = service(true).await;
    let known = service
        .canonical_model(&requested("claude", "opus", Some("high")))
        .await
        .expect("known model");
    assert_eq!(known.model.as_str(), "opus");
    let unknown = service
        .canonical_model(&requested("claude", "no-such-model", None))
        .await
        .expect_err("unknown model");
    assert!(
        matches!(&unknown, AppError::Validation(message) if message.contains("unknown model")),
        "{unknown:?}"
    );
    let effort = service
        .canonical_model(&requested("claude", "opus", Some("turbo")))
        .await
        .expect_err("unsupported effort");
    assert!(matches!(effort, AppError::Validation(_)), "{effort:?}");
}

#[tokio::test]
async fn a_short_cursor_id_resolves_and_other_ids_stay() {
    let service = service(true).await;
    // One catalogue variant: the short id is started as the full id.
    let sol = service
        .canonical_model(&requested("cursor", "grok-4.7", None))
        .await
        .expect("short id");
    assert_eq!(sol.model.as_str(), GROK);
    // The full id and a Claude id come back unchanged.
    let full = service
        .canonical_model(&requested("cursor", GROK, None))
        .await
        .expect("full id");
    assert_eq!(full.model.as_str(), GROK);
    let claude = service
        .canonical_model(&requested("claude", "claude-opus-4-8", None))
        .await
        .expect("claude id");
    assert_eq!(claude.model.as_str(), "claude-opus-4-8");
    // Several variants: the message lists the ids it could be.
    let ambiguous = service
        .canonical_model(&requested("cursor", "gpt-6.2-sol", None))
        .await
        .expect_err("ambiguous");
    let AppError::Validation(message) = ambiguous else {
        panic!("validation expected");
    };
    assert!(
        message.contains(SOL_HIGH) && message.contains(SOL_MEDIUM),
        "{message}"
    );
}

#[tokio::test]
async fn a_provider_the_connector_does_not_list_is_left_to_the_spawn() {
    let service = service(true).await;
    let choice = requested("nowhere", "anything", None);
    let kept = service.canonical_model(&choice).await.expect("kept");
    assert_eq!(kept, choice);
}
