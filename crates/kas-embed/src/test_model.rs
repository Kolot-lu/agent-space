//! Local-embedder double so daemon tests can observe loads without downloading a model.

use crate::error::EmbedError;
use crate::local::{LocalEmbedder, LocalEmbedderConfig, LocalModel};
use crate::model::TextModel;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct UnitModel;

impl TextModel for UnitModel {
    fn embed(&self, texts: Vec<String>) -> Result<Vec<Vec<f32>>, EmbedError> {
        Ok(texts
            .into_iter()
            .map(|_| {
                let mut vector = vec![0.0; 768];
                if let Some(first) = vector.first_mut() {
                    *first = 1.0;
                }
                vector
            })
            .collect())
    }
}

impl LocalEmbedder {
    /// Local embedder that never downloads a model and records loader calls and threads.
    #[must_use]
    pub fn recording_for_tests(seen_threads: Arc<AtomicUsize>, loads: Arc<AtomicUsize>) -> Self {
        Self::with_loader(
            LocalEmbedderConfig {
                cache_dir: std::env::temp_dir().join("kas-embed-test-cache"),
                model: LocalModel::EmbeddingGemma300M,
                threads: 0,
            },
            Arc::new(move |threads| {
                seen_threads.store(threads, Ordering::SeqCst);
                loads.fetch_add(1, Ordering::SeqCst);
                Ok(Arc::new(UnitModel) as Arc<dyn TextModel>)
            }),
        )
    }
}
