//! Behaviour suite for [`SearchIndex`].

use crate::ports::{EmbedModel, ProjectRepo, SearchIndex};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::test_support::abs_path;
use kas_domain::{Chunk, ChunkSource, MemoryRecordId, Project, ProjectId, ProjectName, SearchKind};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic search-index checks against `index`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, index: &dyn SearchIndex) {
    let project = ProjectId::from_uuid(Uuid::from_u128(51));
    let other = ProjectId::from_uuid(Uuid::from_u128(52));
    save_project(projects, project, "SearchA").await;
    save_project(projects, other, "SearchB").await;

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
}

fn chunk(key: &str, kind: SearchKind, title: &str, text: &str) -> Chunk {
    Chunk {
        key: key.into(),
        kind,
        source: ChunkSource::Record(MemoryRecordId::from_uuid(Uuid::from_u128(7))),
        path: None,
        title: title.into(),
        text: text.into(),
    }
}

async fn save_project(projects: &dyn ProjectRepo, id: ProjectId, name: &str) {
    let Some(name) = unwrap_ok(ProjectName::new(name)) else {
        return;
    };
    let mut project = Project::new(id, name, OffsetDateTime::UNIX_EPOCH);
    assert!(project.set_root(abs_path("search-suite")).is_ok());
    assert!(projects.save(&project).await.is_ok());
}
