//! Deterministic [`Embedder`](crate::ports::Embedder) using SHA-256 bytes.

use crate::ports::{EmbedMode, EmbedModel, Embedder, EmbedderStatus};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use sha2::{Digest, Sha256};
use std::sync::Mutex;

const FAKE_DIM: u32 = 32;

/// Hash-based embedder: equal texts yield equal L2-normalised vectors of dim 32.
pub struct FakeEmbedder {
    status: Mutex<EmbedderStatus>,
}

impl FakeEmbedder {
    /// Ready embedder with deterministic hash vectors.
    #[must_use]
    pub fn new() -> Self {
        Self {
            status: Mutex::new(EmbedderStatus::Ready),
        }
    }

    /// Replaces the reported status.
    pub fn set_status(&self, status: EmbedderStatus) {
        *lock(&self.status) = status;
    }
}

impl Default for FakeEmbedder {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl Embedder for FakeEmbedder {
    fn model(&self) -> EmbedModel {
        EmbedModel {
            id: "fake-embedder".into(),
            dim: FAKE_DIM,
        }
    }

    async fn status(&self) -> EmbedderStatus {
        lock(&self.status).clone()
    }

    async fn embed(&self, texts: &[String], _mode: EmbedMode) -> AppResult<Vec<Vec<f32>>> {
        match lock(&self.status).clone() {
            EmbedderStatus::Ready => Ok(texts.iter().map(|text| hash_vector(text)).collect()),
            EmbedderStatus::Disabled
            | EmbedderStatus::Unavailable
            | EmbedderStatus::NotDownloaded
            | EmbedderStatus::Downloading { .. }
            | EmbedderStatus::Failed { .. } => {
                Err(AppError::Provider("fake embedder is not ready".into()))
            }
        }
    }
}

fn hash_vector(text: &str) -> Vec<f32> {
    let digest = Sha256::digest(text.as_bytes());
    let mut vector: Vec<f32> = digest.iter().map(|byte| f32::from(*byte)).collect();
    let norm = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    if norm == 0.0 {
        if let Some(first) = vector.first_mut() {
            *first = 1.0;
        }
        return vector;
    }
    for value in &mut vector {
        *value /= norm;
    }
    vector
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fake_embedder_is_deterministic_and_normalised() {
        let embedder = FakeEmbedder::new();
        let first = embedder
            .embed(&["same text".into()], EmbedMode::Document)
            .await;
        let second = embedder
            .embed(&["same text".into()], EmbedMode::Query)
            .await;
        assert!(first.is_ok());
        assert!(second.is_ok());
        let (Ok(first), Ok(second)) = (first, second) else {
            return;
        };
        assert_eq!(first, second);
        assert_eq!(first[0].len(), 32);
        let norm = first[0]
            .iter()
            .map(|value| f64::from(*value) * f64::from(*value))
            .sum::<f64>()
            .sqrt();
        assert!((norm - 1.0).abs() < 1e-6);
    }
}
