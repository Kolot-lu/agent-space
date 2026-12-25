//! Stable symbol keys: edits and upgrades re-embed only what changed.

use super::support::{
    Fixture, blob, blob_symbol_key, chunk_keys, coverage, fixture, seed_symbols, symbol_key,
};
use kas_app::ports::SearchIndex;
use kas_app::services::IndexReport;

const PATH: &str = "src/lib.rs";
const BOTH: &[(&str, &str)] = &[("alpha", "alphatoken"), ("beta", "betatoken")];

/// Makes blob `tag` of `PATH` hold `symbols` and refreshes the index.
async fn index_version(fx: &Fixture, tag: u8, symbols: &[(&str, &str)]) -> IndexReport {
    let hash = blob(tag);
    seed_symbols(fx, PATH, &hash, symbols);
    fx.fakes.files.set_tracked(vec![(PATH.into(), hash)]);
    fx.service.refresh_index(fx.project).await.expect("refresh")
}

async fn embed(fx: &Fixture) -> usize {
    fx.service
        .embed_pending(fx.project, 8)
        .await
        .expect("embed")
}

#[tokio::test]
async fn editing_one_symbol_re_embeds_only_that_symbol() {
    let fx = fixture().await;
    index_version(&fx, 1, BOTH).await;
    assert_eq!(embed(&fx).await, 2);

    let edited = [("alpha", "alphatoken"), ("beta", "betaedited")];
    let report = index_version(&fx, 2, &edited).await;
    assert_eq!(report.files_indexed, 1);
    assert_eq!(coverage(&fx).await, (1, 2), "alpha kept its vector");
    assert_eq!(embed(&fx).await, 1);
}

#[tokio::test]
async fn per_blob_keys_from_an_older_build_move_without_re_embedding() {
    let fx = fixture().await;
    index_version(&fx, 1, BOTH).await;
    assert_eq!(embed(&fx).await, 2);

    let hash = blob(1);
    let pairs: Vec<(String, String)> = ["alpha", "beta"]
        .iter()
        .map(|name| {
            (
                symbol_key(fx.repo, PATH, name),
                blob_symbol_key(fx.repo, &hash, name),
            )
        })
        .collect();
    let moved = fx
        .fakes
        .search
        .rekey_chunks(fx.project, &pairs)
        .await
        .expect("downgrade");
    assert_eq!(moved, 2);

    let report = fx.service.refresh_index(fx.project).await.expect("upgrade");
    assert_eq!(report.files_unchanged, 1);
    let current: Vec<String> = pairs.iter().map(|(now, _)| now.clone()).collect();
    let old: Vec<String> = pairs.iter().map(|(_, then)| then.clone()).collect();
    assert_eq!(chunk_keys(&fx, &current).await, current);
    assert_eq!(chunk_keys(&fx, &old).await, Vec::<String>::new());
    assert_eq!(coverage(&fx).await, (2, 2));
    assert_eq!(embed(&fx).await, 0);
}

#[tokio::test]
async fn removed_symbol_loses_its_chunk() {
    let fx = fixture().await;
    index_version(&fx, 1, BOTH).await;
    index_version(&fx, 2, &[("alpha", "alphatoken")]).await;
    let beta = symbol_key(fx.repo, PATH, "beta");
    assert_eq!(chunk_keys(&fx, &[beta]).await, Vec::<String>::new());
    let alpha = symbol_key(fx.repo, PATH, "alpha");
    assert_eq!(
        chunk_keys(&fx, std::slice::from_ref(&alpha)).await,
        vec![alpha]
    );
}
