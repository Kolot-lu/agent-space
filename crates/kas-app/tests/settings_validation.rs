//! Validation rules for [`SettingsService`] setters.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{
    catalog_connector, choice, choice_with_effort, load, loaded_empty, project_id, role,
    sample_global,
};
use kas_app::testing::{FakeSettingsRepo, RecordingEventBus};
use kas_app::{AppError, EventBus, SettingsRepo, SettingsService};
use kas_domain::ModelDefaults;
use std::sync::Arc;

#[tokio::test]
async fn rejects_unknown_provider_without_persisting() {
    let (repo, service) = loaded_empty().await;
    let err = service
        .set_global_defaults(ModelDefaults {
            coordinator: choice("missing", "x"),
            worker: choice("claude", "opus"),
        })
        .await;
    assert!(matches!(err, Err(AppError::Validation(msg)) if msg.contains("unknown provider")));
    assert_eq!(service.global_defaults(), sample_global());
    assert!(repo.load().await.expect("load").global.is_none());
}

#[tokio::test]
async fn rejects_unknown_model_without_persisting() {
    let (_repo, service) = loaded_empty().await;
    let err = service
        .set_global_defaults(ModelDefaults {
            coordinator: choice("claude", "missing-model"),
            worker: choice("claude", "sonnet"),
        })
        .await;
    assert!(matches!(err, Err(AppError::Validation(msg)) if msg.contains("unknown model")));
    assert_eq!(service.global_defaults(), sample_global());
}

#[tokio::test]
async fn unknown_model_suggests_prefix_matches() {
    let cases: &[(&str, &str, Option<&str>)] = &[
        ("cursor", "default", Some("did you mean `default[]`")),
        ("cursor", "role-m", Some("did you mean `role-model`")),
        ("cursor", "zzz", None),
        ("claude", "missing-model", None),
    ];
    for (provider, model, hint) in cases {
        let (_repo, service) = loaded_empty().await;
        let err = service
            .set_global_defaults(ModelDefaults {
                coordinator: choice(provider, model),
                worker: choice("claude", "sonnet"),
            })
            .await
            .expect_err("must reject");
        let AppError::Validation(msg) = err else {
            panic!("expected Validation, got {err:?}");
        };
        assert!(
            msg.contains(&format!(
                "unknown model `{model}` for provider `{provider}`"
            )),
            "msg={msg}"
        );
        match hint {
            Some(expected) => assert!(msg.contains(expected), "msg={msg}"),
            None => assert!(!msg.contains("did you mean"), "msg={msg}"),
        }
    }
}

#[tokio::test]
async fn rejects_unsupported_effort_without_persisting() {
    let repo = Arc::new(FakeSettingsRepo::new());
    let service = load(Arc::clone(&repo), sample_global()).await;
    let err = service
        .set_role_override(
            project_id(6),
            role("core"),
            Some(choice_with_effort("fake", "reasoner", "xhigh")),
        )
        .await;
    assert!(
        matches!(err, Err(AppError::Validation(msg)) if msg.contains("unsupported reasoning effort"))
    );
    assert_eq!(repo.load().await.expect("load").roles.len(), 0);
}

#[tokio::test]
async fn rejects_coordinator_without_mcp_without_persisting() {
    let repo = Arc::new(FakeSettingsRepo::new());
    let service = load(Arc::clone(&repo), sample_global()).await;
    let err = service
        .set_project_defaults(
            project_id(7),
            Some(ModelDefaults {
                coordinator: choice("no-mcp", "plain"),
                worker: choice("claude", "sonnet"),
            }),
        )
        .await;
    assert!(matches!(err, Err(AppError::Validation(msg)) if msg.contains("does not support MCP")));
    assert_eq!(service.project_defaults(project_id(7)), None);
}

#[tokio::test]
async fn valid_global_defaults_persist() {
    let repo = Arc::new(FakeSettingsRepo::new());
    let service = load(Arc::clone(&repo), sample_global()).await;
    let defaults = ModelDefaults {
        coordinator: choice_with_effort("fake", "reasoner", "high"),
        worker: choice("claude", "haiku"),
    };
    service
        .set_global_defaults(defaults.clone())
        .await
        .expect("set");
    assert_eq!(service.global_defaults(), defaults);
    let stored = repo.load().await.expect("load");
    assert_eq!(stored.global, Some(defaults));
}

#[tokio::test]
async fn rejects_planned_provider_without_persisting() {
    let repo = Arc::new(FakeSettingsRepo::new());
    let connector = catalog_connector();
    connector
        .register_planned("codex", "Codex CLI")
        .expect("planned");
    let service = SettingsService::load(
        Arc::clone(&repo) as Arc<dyn SettingsRepo>,
        connector as Arc<dyn kas_app::AgentConnector>,
        Arc::new(RecordingEventBus::new()) as Arc<dyn EventBus>,
        sample_global(),
    )
    .await
    .expect("load planned");
    let err = service
        .set_global_defaults(ModelDefaults {
            coordinator: choice("codex", "gpt-5"),
            worker: choice("claude", "sonnet"),
        })
        .await;
    assert!(
        matches!(err, Err(AppError::Validation(msg)) if msg.contains("Provider `codex` is not supported yet"))
    );
    assert_eq!(service.global_defaults(), sample_global());
    assert!(repo.load().await.expect("load").global.is_none());
}

#[tokio::test]
async fn load_keeps_stored_planned_provider() {
    let repo = Arc::new(FakeSettingsRepo::new());
    let stored = ModelDefaults {
        coordinator: choice("codex", "gpt-5"),
        worker: choice("claude", "sonnet"),
    };
    repo.save_global(&stored).await.expect("save");
    let service = load(repo, sample_global()).await;
    assert_eq!(service.global_defaults(), stored);
}
