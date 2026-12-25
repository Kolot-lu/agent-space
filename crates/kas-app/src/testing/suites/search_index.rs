//! Behaviour suite for [`SearchIndex`].

use crate::ports::{EmbedModel, ProjectRepo, SearchIndex};
use crate::testing::suites::helpers::save_suite_project;
use kas_domain::{Chunk, ChunkSource, ProjectId, SearchKind};
use uuid::Uuid;

/// Runs the generic search-index checks against `index`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, index: &dyn SearchIndex) {
    let project = ProjectId::from_uuid(Uuid::from_u128(51));
    let other = ProjectId::from_uuid(Uuid::from_u128(52));
    save_suite_project(projects, project, "SearchA", "search-suite").await;
    save_suite_project(projects, other, "SearchB", "search-suite").await;

    let model = suite_model();
    let alpha = chunk(
        "rec:a",
        SearchKind::Fact,
        "Alpha title",
        "alpha body unique",
    );
    let beta = chunk("rec:b", SearchKind::Decision, "Beta title", "beta body");
    let foreign = chunk("rec:c", SearchKind::Fact, "Alpha foreign", "alpha foreign");
    index
        .upsert_chunks(project, &[alpha.clone(), beta.clone()])
        .await
        .ok();
    index.upsert_chunks(other, &[foreign]).await.ok();

    let hits = index.keyword(project, "unique", &[], 10).await.ok();
    assert_eq!(hits.as_deref(), Some(["rec:a".to_string()].as_slice()));
    let missed = index.keyword(project, "zzzabsent", &[], 10).await.ok();
    assert_eq!(missed.as_ref().map(Vec::len), Some(0));

    let kinds = index
        .keyword(project, "title", &[SearchKind::Decision], 10)
        .await
        .ok();
    assert_eq!(kinds.as_deref(), Some(["rec:b".to_string()].as_slice()));

    let isolated = index.keyword(other, "unique", &[], 10).await.ok();
    assert_eq!(isolated.as_ref().map(Vec::len), Some(0));

    let pending = index.unembedded(project, &model, 10).await.ok();
    assert_eq!(pending.as_ref().map(Vec::len), Some(2));
    assert_eq!(index.coverage(project, &model).await.ok(), Some((0, 2)));

    index
        .store_vectors(
            project,
            &model,
            &[
                ("rec:a".into(), vec![1.0, 0.0]),
                ("rec:b".into(), vec![0.0, 1.0]),
            ],
        )
        .await
        .ok();
    let after = index.unembedded(project, &model, 10).await.ok();
    assert_eq!(after.as_ref().map(Vec::len), Some(0));
    assert_eq!(index.coverage(project, &model).await.ok(), Some((2, 2)));

    let nearest = index
        .nearest(project, &model, &[1.0, 0.0], &[], 10)
        .await
        .ok();
    assert_eq!(
        nearest
            .as_ref()
            .and_then(|keys| keys.first())
            .map(String::as_str),
        Some("rec:a")
    );

    index.remove_chunks(project, &["rec:a".into()]).await.ok();
    let gone = index.chunks(project, &["rec:a".into()]).await.ok();
    assert_eq!(gone.as_ref().map(Vec::len), Some(0));
    assert_eq!(index.coverage(project, &model).await.ok(), Some((1, 1)));

    index
        .upsert_chunks(
            project,
            &[
                chunk("plan:node:1@aa", SearchKind::Plan, "Node", "plan node"),
                chunk("sum:src@h", SearchKind::Summary, "src", "summary"),
            ],
        )
        .await
        .ok();
    index
        .upsert_chunks(
            other,
            &[chunk(
                "plan:node:2@bb",
                SearchKind::Plan,
                "Foreign",
                "foreign plan",
            )],
        )
        .await
        .ok();
    let prefixed = index.chunk_keys(project, "plan:").await.ok();
    assert_eq!(
        prefixed.as_deref(),
        Some(["plan:node:1@aa".to_string()].as_slice())
    );
    let recs = index.chunk_keys(project, "rec:").await.ok();
    assert_eq!(recs.as_deref(), Some(["rec:b".to_string()].as_slice()));
    let isolated = index.chunk_keys(other, "plan:").await.ok();
    assert_eq!(
        isolated.as_deref(),
        Some(["plan:node:2@bb".to_string()].as_slice())
    );
    vector_upkeep(projects, index).await;
}

fn suite_model() -> EmbedModel {
    EmbedModel {
        id: "suite-model".into(),
        dim: 2,
    }
}

/// Trivial symbols get no vector, text edits drop vectors, renames keep them.
async fn vector_upkeep(projects: &dyn ProjectRepo, index: &dyn SearchIndex) {
    let model = &suite_model();
    let project = ProjectId::from_uuid(Uuid::from_u128(53));
    save_suite_project(projects, project, "SearchC", "search-suite").await;
    let trivial = symbol("sym:t", "fn t()\n{ 1 }");
    let documented = symbol("sym:d", "fn d()\n/// Does d.\n{ 2 }");
    index
        .upsert_chunks(project, &[trivial, documented.clone()])
        .await
        .ok();
    let pending = index.unembedded(project, model, 10).await.ok();
    let keys: Option<Vec<&str>> = pending
        .as_ref()
        .map(|rows| rows.iter().map(|chunk| chunk.key.as_str()).collect());
    assert_eq!(keys, Some(vec!["sym:d"]));
    assert_eq!(index.coverage(project, model).await.ok(), Some((0, 1)));

    index
        .store_vectors(project, model, &[("sym:d".into(), vec![1.0, 0.0])])
        .await
        .ok();
    index.upsert_chunks(project, &[documented]).await.ok();
    assert_eq!(index.coverage(project, model).await.ok(), Some((1, 1)));

    assert_eq!(
        index
            .rekey_chunks(project, &[("sym:d".into(), "sym:moved".into())])
            .await
            .ok(),
        Some(1)
    );
    let moved = index.chunks(project, &["sym:moved".into()]).await.ok();
    assert_eq!(
        moved
            .as_ref()
            .and_then(|rows| rows.first())
            .map(|chunk| chunk.key.as_str()),
        Some("sym:moved")
    );
    let gone = index.chunks(project, &["sym:d".into()]).await.ok();
    assert_eq!(gone.as_ref().map(Vec::len), Some(0));
    assert_eq!(index.coverage(project, model).await.ok(), Some((1, 1)));
    let nearest = index
        .nearest(project, model, &[1.0, 0.0], &[], 5)
        .await
        .ok();
    assert_eq!(nearest, Some(vec!["sym:moved".to_string()]));
    let skipped = index
        .rekey_chunks(
            project,
            &[
                ("sym:missing".into(), "sym:x".into()),
                ("sym:t".into(), "sym:moved".into()),
            ],
        )
        .await
        .ok();
    assert_eq!(skipped, Some(0));

    let edited = symbol("sym:moved", "fn d()\n/// Does d, edited.\n{ 3 }");
    index.upsert_chunks(project, &[edited]).await.ok();
    assert_eq!(index.coverage(project, model).await.ok(), Some((0, 1)));
}

fn symbol(key: &str, text: &str) -> Chunk {
    Chunk {
        key: key.to_owned(),
        kind: SearchKind::Symbol,
        source: ChunkSource::Symbol {
            path: "src/lib.rs".into(),
            qualified: key.to_owned(),
        },
        path: Some("src/lib.rs".into()),
        repo: None,
        title: key.to_owned(),
        text: text.to_owned(),
    }
}

fn chunk(key: &str, kind: SearchKind, title: &str, text: &str) -> Chunk {
    Chunk {
        key: key.to_owned(),
        kind,
        source: ChunkSource::Summary {
            path: "suite".into(),
        },
        path: Some("suite".into()),
        repo: None,
        title: title.to_owned(),
        text: text.to_owned(),
    }
}
