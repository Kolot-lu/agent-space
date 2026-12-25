//! Local embedding models available without an API key.

use kas_app::ports::EmbedModel;

/// Local embedding model available without an API key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocalModel {
    /// Default multilingual model: the 4-bit build of `EmbeddingGemma` 300M
    /// (`embeddinggemma-300m-q4`, 768 dims).
    #[default]
    EmbeddingGemma300M,
    /// Smaller code-oriented alternative (`jina-embeddings-v2-base-code`, 768 dims).
    JinaCodeV2Base,
}

impl LocalModel {
    /// Port identifier and dimension for this model.
    #[must_use]
    pub fn embed_model(self) -> EmbedModel {
        match self {
            Self::EmbeddingGemma300M => EmbedModel {
                id: "embeddinggemma-300m-q4".into(),
                dim: 768,
            },
            Self::JinaCodeV2Base => EmbedModel {
                id: "jina-embeddings-v2-base-code".into(),
                dim: 768,
            },
        }
    }

    /// Name shown on the semantic-search screens.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::EmbeddingGemma300M => "EmbeddingGemma 300M (q4)",
            Self::JinaCodeV2Base => "Jina embeddings v2 base code",
        }
    }

    /// Hugging Face repo that `fastembed` 8 downloads for this model.
    ///
    /// The repo also holds the full-precision Gemma files, which this build no longer uses.
    #[must_use]
    pub const fn hub_repo(self) -> &'static str {
        match self {
            Self::EmbeddingGemma300M => "onnx-community/embeddinggemma-300m-ONNX",
            Self::JinaCodeV2Base => "jinaai/jina-embeddings-v2-base-code",
        }
    }

    /// Folder `hf-hub` uses under the models cache: `models--` plus the repo id with `/` as `--`.
    #[must_use]
    pub fn cache_folder(self) -> String {
        format!("models--{}", self.hub_repo().replace('/', "--"))
    }

    /// Approximate bytes `fastembed` downloads for this model.
    ///
    /// Sum of Hugging Face file sizes for the files `fastembed` 8 fetches:
    /// the ONNX graph (and external data when present), `tokenizer.json`,
    /// `config.json`, `special_tokens_map.json` and `tokenizer_config.json`.
    /// Sizes were read from the Hub tree API for
    /// `onnx-community/embeddinggemma-300m-ONNX` and
    /// `jinaai/jina-embeddings-v2-base-code`.
    #[must_use]
    pub const fn download_bytes(self) -> u64 {
        match self {
            // 519_322 + 196_725_760 + 20_323_312 + 1_765 + 662 + 1_156_830
            Self::EmbeddingGemma300M => 218_727_651,
            // 641_517_466 + 2_561_316 + 1_216 + 280 + 493
            Self::JinaCodeV2Base => 644_080_771,
        }
    }
}
