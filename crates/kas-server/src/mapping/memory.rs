//! Memory status DTOs.

use super::time::unix_millis;
use kas_app::ports::EmbedderStatus;
use kas_app::services::MemoryStatus as AppMemoryStatus;
use kas_protocol::{EmbedderState, MemoryStatus, SemanticSearchStatus};

/// Maps an application memory status onto the wire DTO.
#[must_use]
pub(crate) fn memory_status(status: &AppMemoryStatus) -> MemoryStatus {
    MemoryStatus {
        files: status.files,
        symbols: status.symbols,
        records: status.records,
        vectors_embedded: status.vectors.0,
        vectors_total: status.vectors.1,
        embedder: embedder_state(&status.embedder),
        last_indexed_at: status.last_indexed_at.map(unix_millis),
    }
}

/// Maps the semantic-search switch and embedder status onto the wire DTO.
#[must_use]
pub(crate) fn semantic_search_status(
    enabled: bool,
    status: &EmbedderStatus,
) -> SemanticSearchStatus {
    SemanticSearchStatus {
        enabled,
        embedder: embedder_state(status),
    }
}

fn embedder_state(status: &EmbedderStatus) -> EmbedderState {
    match status {
        EmbedderStatus::Disabled => EmbedderState::Disabled,
        EmbedderStatus::NotDownloaded => EmbedderState::NotDownloaded,
        EmbedderStatus::Downloading { done, total } => EmbedderState::Downloading {
            done: *done,
            total: *total,
        },
        EmbedderStatus::Ready => EmbedderState::Ready,
        EmbedderStatus::Failed { reason } => EmbedderState::Failed {
            reason: reason.clone(),
        },
    }
}
