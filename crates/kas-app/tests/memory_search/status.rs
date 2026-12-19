//! Status counts over files, symbols, records and vectors.

use super::support::{
    dummy_repo, embed_project_chunks, fixture, remember_fact, sample_file, sample_symbol,
    save_symbols,
};
use kas_app::ports::EmbedderStatus;

#[tokio::test]
async fn status_counts_files_symbols_records_and_vectors() {
    let fx = fixture().await;
    let symbols = vec![
        sample_symbol("src/a.rs", "alpha", 0.5, "fn alpha()"),
        sample_symbol("src/a.rs", "beta", 0.4, "fn beta()"),
    ];
    save_symbols(&fx, dummy_repo(), &sample_file("src/a.rs", symbols)).await;
    remember_fact(&fx, "Counted", "status sees this record", None).await;
    embed_project_chunks(&fx).await;
    let status = fx.service.status(fx.project).await.expect("status");
    assert_eq!(status.files, 1);
    assert_eq!(status.symbols, 2);
    assert_eq!(status.records, 1);
    assert_eq!(status.vectors, (1, 1));
    assert_eq!(status.embedder, EmbedderStatus::Ready);
}
