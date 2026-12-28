//! Project memory status DTOs on the wire.

use crate::ids::UnixMillis;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Lifecycle of the embedding model shown to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum EmbedderState {
    /// Semantic search is switched off.
    Disabled,
    /// This computer cannot run semantic search.
    Unavailable,
    /// The local model is not on disk yet.
    NotDownloaded,
    /// Model download in progress.
    Downloading {
        /// Bytes downloaded so far.
        done: u64,
        /// Total bytes when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        total: Option<u64>,
    },
    /// Ready to embed.
    Ready,
    /// Embedder failed.
    Failed {
        /// Failure reason.
        reason: String,
    },
}

/// Size and health of a project's memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MemoryStatus {
    /// Indexed files.
    pub files: u64,
    /// Indexed symbols.
    pub symbols: u64,
    /// Authored records of any status.
    pub records: u64,
    /// Chunks that already have a vector for the current model.
    pub vectors_embedded: u64,
    /// Chunks in the project's search index.
    pub vectors_total: u64,
    /// Embedding model state.
    pub embedder: EmbedderState,
    /// Last successful index refresh since the daemon started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_indexed_at: Option<UnixMillis>,
}

/// Local embedding model files shown with the semantic-search switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SemanticModelInfo {
    /// Display name of the local embedding model.
    pub name: String,
    /// Approximate download size in bytes.
    pub download_bytes: u64,
    /// Absolute path of the models cache directory.
    pub location: String,
    /// Free bytes on the volume that holds [`Self::location`].
    pub disk_free_bytes: u64,
}

/// Device-wide semantic-search switch after a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SemanticSearchStatus {
    /// Whether the user has switched semantic search on.
    pub enabled: bool,
    /// Current embedding model state.
    pub embedder: EmbedderState,
    /// Model the switch uses.
    pub model: SemanticModelInfo,
}
