//! Model catalogs per provider: static fallbacks and fixture/`session/new` parse.
//!
//! Live discovery lives in [`crate::AcpModelDiscovery`]; persistence in `kas-store`.

mod parse;
mod types;

pub use parse::{parse_models_from_acp_jsonl, parse_models_from_session_new};
pub use types::{CatalogSource, ModelCatalog, ModelCatalogEntry, catalog_snapshot};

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
        let opus = models
            .iter()
            .find(|m| m.id().as_str() == "opus")
            .expect("opus");
        assert_eq!(opus.display_name(), Some("Opus 5.5"));
        insta::assert_json_snapshot!(
            "claude_discovered_models",
            catalog_snapshot(&ModelCatalog::discovered(
                ProviderId::new("claude").expect("id"),
                models,
            ))
        );
    }

    #[test]
    fn claude_session_effort_option_applies_to_every_model() {
        let text = std::fs::read_to_string(fixture_path("claude/basic.jsonl")).expect("read");
        let models = parse_models_from_acp_jsonl(&text);
        let expected: Vec<ReasoningEffort> = ["low", "medium", "high", "xhigh", "max"]
            .into_iter()
            .map(|value| ReasoningEffort::new(value).expect("effort"))
            .collect();
        assert!(models.len() > 1);
        for model in &models {
            assert_eq!(model.reasoning_efforts(), expected.as_slice(), "{model:?}");
        }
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
        let auto = models
            .iter()
            .find(|m| m.id().as_str() == "default[]")
            .expect("default");
        assert_eq!(auto.display_name(), Some("Auto"));
        insta::assert_json_snapshot!(
            "cursor_discovered_models",
            catalog_snapshot(&ModelCatalog::discovered(
                ProviderId::new("cursor").expect("id"),
                models,
            ))
        );
    }

    #[test]
    fn parses_opencode_model_catalog_fixture() {
        let text =
            std::fs::read_to_string(fixture_path("opencode/model-catalog.json")).expect("read");
        let value: Value = serde_json::from_str(&text).expect("json");
        let models = parse_models_from_session_new(&value);
        assert!(
            models
                .iter()
                .any(|m| m.id().as_str() == "opencode/big-pickle")
        );
        assert!(
            models
                .iter()
                .any(|m| m.id().as_str().starts_with("opencode-go/"))
        );
        insta::assert_json_snapshot!(
            "opencode_discovered_models",
            catalog_snapshot(&ModelCatalog::discovered(
                ProviderId::new("opencode").expect("id"),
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
