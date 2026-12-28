//! Memory status DTOs.

use super::time::unix_millis;
use kas_app::ports::EmbedderStatus;
use kas_app::services::{MemoryStatus as AppMemoryStatus, SemanticSearchStatus as AppStatus};
use kas_protocol::{EmbedderState, MemoryStatus, SemanticModelInfo, SemanticSearchStatus};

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

/// Maps the device-wide semantic-search snapshot onto the wire DTO.
#[must_use]
pub(crate) fn semantic_search_status(status: &AppStatus) -> SemanticSearchStatus {
    SemanticSearchStatus {
        enabled: status.enabled,
        embedder: embedder_state(&status.embedder),
        model: SemanticModelInfo {
            name: status.model.name.clone(),
            download_bytes: status.model.download_bytes,
            location: status.model.location.clone(),
            disk_free_bytes: status.model.disk_free_bytes,
        },
    }
}

fn embedder_state(status: &EmbedderStatus) -> EmbedderState {
    match status {
        EmbedderStatus::Disabled => EmbedderState::Disabled,
        EmbedderStatus::Unavailable => EmbedderState::Unavailable,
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
