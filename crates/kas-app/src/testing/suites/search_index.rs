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

    let model = EmbedModel {
        id: "suite-model".into(),
        dim: 2,
    };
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
