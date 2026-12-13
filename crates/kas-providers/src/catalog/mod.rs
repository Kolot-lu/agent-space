//! Model catalogs per provider: static fallbacks, fixture discovery, in-memory cache.
//!
//! Live CLI discovery is out of scope here; tests and callers feed **recorded** ACP
//! `session/new` payloads (JSON or JSONL). Persistence belongs to Settings/store later.

mod parse;
mod types;

pub use parse::{parse_models_from_acp_jsonl, parse_models_from_session_new};
pub use types::{
    CatalogSource, ModelCatalog, ModelCatalogCache, ModelCatalogEntry, catalog_snapshot,
};

/// Path under `tests/fixtures/` relative to this crate (unit tests).
#[cfg(test)]
#[must_use]
pub(crate) fn fixture_path(rel: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(rel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::{ProviderId, ReasoningEffort};
    use serde_json::Value;

    #[test]
    fn parses_claude_model_catalog_fixture() {
        let text =
            std::fs::read_to_string(fixture_path("claude/model-catalog.json")).expect("read");
        let value: Value = serde_json::from_str(&text).expect("json");
        let models = parse_models_from_session_new(&value);
        assert!(models.iter().any(|m| m.id().as_str() == "haiku"));
        assert!(models.iter().any(|m| m.id().as_str() == "opus"));
        insta::assert_json_snapshot!(
            "claude_discovered_models",
            catalog_snapshot(&ModelCatalog::discovered(
                ProviderId::new("claude").expect("id"),
                models,
            ))
        );
    }

    #[test]
    fn parses_cursor_model_catalog_fixture() {
        let text =
            std::fs::read_to_string(fixture_path("cursor/model-catalog.json")).expect("read");
        let value: Value = serde_json::from_str(&text).expect("json");
        let models = parse_models_from_session_new(&value);
        assert!(models.iter().any(|m| m.id().as_str() == "default[]"));
        assert!(
            models
                .iter()
                .any(|m| m.id().as_str().starts_with("composer-2.5"))
        );
        let with_effort = models
            .iter()
            .find(|m| m.id().as_str().contains("reasoning_effort="))
            .expect("effort model");
        assert_ne!(with_effort.reasoning_efforts(), &[]);
        insta::assert_json_snapshot!(
            "cursor_discovered_models",
            catalog_snapshot(&ModelCatalog::discovered(
                ProviderId::new("cursor").expect("id"),
                models,
            ))
        );
    }

    #[test]
    fn extracts_bracket_efforts() {
        let efforts = parse::efforts_from_bracket_params_for_test(
            "grok-4.7[context=256k,reasoning_effort=high,fast=true]",
        );
        assert_eq!(efforts, vec![ReasoningEffort::new("high").expect("effort")]);
        assert_eq!(
            parse::efforts_from_bracket_params_for_test("default[]"),
            Vec::<ReasoningEffort>::new()
        );
    }
}
