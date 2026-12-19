//! Model-specific query and document prefixes.

use crate::local::LocalModel;
use kas_app::ports::EmbedMode;

const GEMMA_DOCUMENT: &str = "title: none | text: ";
const GEMMA_QUERY: &str = "task: search result | query: ";

/// Returns `text` with the prefix required by `model` and `mode`.
#[must_use]
pub(crate) fn apply_prefix(model: LocalModel, mode: EmbedMode, text: &str) -> String {
    match (model, mode) {
        (LocalModel::JinaCodeV2Base, _) => text.to_owned(),
        (LocalModel::EmbeddingGemma300M, EmbedMode::Document) => {
            format!("{GEMMA_DOCUMENT}{text}")
        }
        (LocalModel::EmbeddingGemma300M, EmbedMode::Query) => format!("{GEMMA_QUERY}{text}"),
    }
}

#[cfg(test)]
mod tests {
    use super::apply_prefix;
    use crate::local::LocalModel;
    use kas_app::ports::EmbedMode;

    #[test]
    fn prefix_table() {
        let cases = [
            (
                LocalModel::EmbeddingGemma300M,
                EmbedMode::Document,
                "title: none | text: hello",
            ),
            (
                LocalModel::EmbeddingGemma300M,
                EmbedMode::Query,
                "task: search result | query: hello",
            ),
            (LocalModel::JinaCodeV2Base, EmbedMode::Document, "hello"),
            (LocalModel::JinaCodeV2Base, EmbedMode::Query, "hello"),
        ];
        for (model, mode, expected) in cases {
            assert_eq!(apply_prefix(model, mode, "hello"), expected);
        }
    }
}
