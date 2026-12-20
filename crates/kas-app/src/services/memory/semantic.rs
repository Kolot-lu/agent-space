//! Device-wide semantic-search status shown to the UI.

use crate::ports::EmbedderStatus;

/// Model files the semantic-search switch would download or already holds.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Device-wide semantic-search switch, embedder state and model files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticSearchStatus {
    /// Whether the user has switched semantic search on.
    pub enabled: bool,
    /// Current embedding model state.
    pub embedder: EmbedderStatus,
    /// Model the switch uses.
    pub model: SemanticModelInfo,
}
