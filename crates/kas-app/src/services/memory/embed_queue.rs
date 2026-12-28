//! Background embedding queue step (`embed_pending`).

use super::MemoryService;
use super::lookup_project;
use crate::ports::{EmbedMode, EmbedderStatus};
use crate::{AppError, AppResult};
use kas_domain::{Chunk, ProjectId};

impl MemoryService {
    /// Embeds up to `batch` chunks that still have no vector for the current model.
    ///
    /// A zero batch or a disabled embedder stores nothing. Partial batches are never written.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for an unknown project, [`AppError::Provider`] when the
    /// embedder returns the wrong vector count or fails, or storage failures.
    pub async fn embed_pending(&self, project: ProjectId, batch: usize) -> AppResult<usize> {
        if batch == 0 {
            return Ok(0);
        }
        lookup_project(&self.deps, project).await?;
        if matches!(
            self.memory.embedder.status().await,
            EmbedderStatus::Disabled | EmbedderStatus::Unavailable
        ) {
            return Ok(0);
        }
        let model = self.memory.embedder.model();
        let chunks = self
            .memory
            .search
            .unembedded(project, &model, batch)
            .await?;
        if chunks.is_empty() {
            return Ok(0);
        }
        let texts: Vec<String> = chunks.iter().map(embed_text).collect();
        let vectors = self
            .memory
            .embedder
            .embed(&texts, EmbedMode::Document)
            .await?;
        if vectors.len() != chunks.len() {
            return Err(AppError::Provider(format!(
                "embedder returned {} vectors for {} chunks",
                vectors.len(),
                chunks.len()
            )));
        }
        let pairs: Vec<(String, Vec<f32>)> = chunks
            .into_iter()
            .zip(vectors)
            .map(|(chunk, vector)| (chunk.key, vector))
            .collect();
        let stored = pairs.len();
        self.memory
            .search
            .store_vectors(project, &model, &pairs)
            .await?;
        Ok(stored)
    }
}

fn embed_text(chunk: &Chunk) -> String {
    format!("{}\n{}", chunk.title, chunk.text)
}
