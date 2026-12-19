//! Manual check: embed two sentences with the local model and print dims and cosine.

use kas_app::ports::{EmbedMode, Embedder};
use kas_embed::{LocalEmbedder, LocalEmbedderConfig, LocalModel};
use std::io::{self, Write};

#[tokio::main]
async fn main() {
    let cache = match tempfile_dir() {
        Ok(path) => path,
        Err(error) => {
            let _ = writeln!(io::stderr(), "cache dir: {error}");
            return;
        }
    };
    let embedder = LocalEmbedder::new(LocalEmbedderConfig {
        cache_dir: cache,
        model: LocalModel::EmbeddingGemma300M,
        threads: 4,
    });
    let vectors = embedder
        .embed(
            &[
                "The cat sits on the mat.".into(),
                "A feline rests on a rug.".into(),
            ],
            EmbedMode::Document,
        )
        .await;
    match vectors {
        Ok(vectors) if vectors.len() == 2 => {
            let cosine: f32 = vectors[0]
                .iter()
                .zip(&vectors[1])
                .map(|(left, right)| left * right)
                .sum();
            let _ = writeln!(io::stdout(), "dim={} cosine={cosine:.4}", vectors[0].len());
        }
        Ok(_) => {
            let _ = writeln!(io::stderr(), "expected two vectors");
        }
        Err(error) => {
            let _ = writeln!(io::stderr(), "{error}");
        }
    }
}

fn tempfile_dir() -> io::Result<std::path::PathBuf> {
    let path = std::env::temp_dir().join("kas-embed-example");
    std::fs::create_dir_all(&path)?;
    Ok(path)
}
