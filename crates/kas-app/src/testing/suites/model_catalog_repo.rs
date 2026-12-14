//! Behaviour suite for [`ModelCatalogRepo`].

use crate::ports::{ModelCatalogRepo, ModelOption, StoredModelCatalog};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::{ModelId, ProviderId, ReasoningEffort};
use time::{Duration, OffsetDateTime};

/// Runs the generic [`ModelCatalogRepo`] checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(repo: &dyn ModelCatalogRepo) {
    let Some(provider) = unwrap_ok(ProviderId::new("claude")) else {
        return;
    };
    assert!(unwrap_ok(repo.load(&provider).await).flatten().is_none());

    let Some(model) = unwrap_ok(ModelId::new("opus")) else {
        return;
    };
    let Some(effort) = unwrap_ok(ReasoningEffort::new("high")) else {
        return;
    };
    let catalog = StoredModelCatalog {
        provider: provider.clone(),
        models: vec![ModelOption {
            id: model,
            display_name: Some("Opus".to_owned()),
            reasoning_efforts: vec![effort],
        }],
        provider_version: Some("1.2.3".to_owned()),
        discovered_at: OffsetDateTime::UNIX_EPOCH + Duration::hours(1),
    };
    assert!(repo.save(&catalog).await.is_ok());
    let loaded = unwrap_ok(repo.load(&provider).await).flatten();
    assert_eq!(loaded.as_ref(), Some(&catalog));

    let Some(haiku) = unwrap_ok(ModelId::new("haiku")) else {
        return;
    };
    let updated = StoredModelCatalog {
        models: vec![ModelOption {
            id: haiku,
            display_name: None,
            reasoning_efforts: Vec::new(),
        }],
        provider_version: Some("1.2.4".to_owned()),
        discovered_at: OffsetDateTime::UNIX_EPOCH + Duration::hours(2),
        ..catalog
    };
    assert!(repo.save(&updated).await.is_ok());
    let reloaded = unwrap_ok(repo.load(&provider).await).flatten();
    assert_eq!(reloaded.as_ref(), Some(&updated));

    let empty = StoredModelCatalog {
        models: Vec::new(),
        ..updated
    };
    assert!(repo.save(&empty).await.is_err());
}
