//! Live `EmbeddingGemma` download. Ignored in the default test run.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::{EmbedMode, Embedder};
use kas_embed::{LocalEmbedder, LocalEmbedderConfig, LocalModel};

#[tokio::test]
#[ignore = "downloads EmbeddingGemma (~1.2 GiB) and needs several GiB of RAM"]
async fn embeddinggemma_downloads_and_ranks_related_pair() {
    let cache = tempfile::tempdir().expect("temp cache dir");
    let embedder = LocalEmbedder::new(LocalEmbedderConfig {
        cache_dir: cache.path().to_path_buf(),
        model: LocalModel::EmbeddingGemma300M,
        threads: 4,
    });
    let docs = embedder
        .embed(
            &[
                "The cat sits on the mat.".into(),
                "A feline rests on a rug.".into(),
                "Quantum chromodynamics describes the strong interaction.".into(),
            ],
            EmbedMode::Document,
        )
        .await;
    assert!(docs.is_ok());
    let Ok(docs) = docs else {
        return;
    };
    assert_eq!(docs.len(), 3);
    assert_eq!(docs[0].len(), 768);
    let related = cosine(&docs[0], &docs[1]);
    let unrelated = cosine(&docs[0], &docs[2]);
    assert!(related > unrelated);
}

fn cosine(left: &[f32], right: &[f32]) -> f32 {
    left.iter().zip(right).map(|(a, b)| a * b).sum()
}
