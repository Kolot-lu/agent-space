//! Retire, history, browse and UI search counts.

use super::support::{fact, fixture, memory_changed_count};
use kas_app::AppError;
use kas_domain::{MemoryKind, NewRecord, RecordStatus, SearchKind, Sender};

#[tokio::test]
async fn retire_drops_the_record_from_search_and_publishes() {
    let fx = fixture().await;
    let record = fx
        .service
        .remember(
            fx.project,
            Sender::User,
            fact("Gone", "retiretoken lives here", None),
        )
        .await
        .expect("remember");
    fx.service
        .retire(fx.project, record.id())
        .await
        .expect("retire");
    let loaded = fx
        .service
        .record(fx.project, record.id())
        .await
        .expect("load");
    assert_eq!(loaded.status(), RecordStatus::Retired);
    let hits = fx
        .service
        .search(fx.project, super::support::query("retiretoken"))
        .await
        .expect("search");
    assert!(hits.hits.is_empty(), "{:?}", hits.hits);
    assert_eq!(memory_changed_count(&fx), 2);
}

#[tokio::test]
async fn history_walks_supersede_chain_newest_first() {
    let fx = fixture().await;
    let first = fx
        .service
        .remember(fx.project, Sender::User, fact("Chain", "v1", None))
        .await
        .expect("remember");
    let second = fx
        .service
        .supersede(fx.project, first.id(), "v2".into(), Sender::User)
        .await
        .expect("supersede");
    let third = fx
        .service
        .supersede(fx.project, second.id(), "v3".into(), Sender::User)
        .await
        .expect("supersede");
    let history = fx
        .service
        .history(fx.project, third.id())
        .await
        .expect("history");
    let bodies: Vec<&str> = history.iter().map(kas_domain::MemoryRecord::body).collect();
    assert_eq!(bodies, ["v3", "v2", "v1"]);
}

#[tokio::test]
async fn browse_returns_live_records_newest_first() {
    let fx = fixture().await;
    fx.service
        .remember(fx.project, Sender::User, fact("Old", "old body", None))
        .await
        .expect("old");
    let newest = fx
        .service
        .remember(fx.project, Sender::User, fact("New", "new body", None))
        .await
        .expect("new");
    let retired = fx
        .service
        .remember(fx.project, Sender::User, fact("Gone", "gone body", None))
        .await
        .expect("gone");
    fx.service
        .retire(fx.project, retired.id())
        .await
        .expect("retire");
    let live = fx
        .service
        .browse(fx.project, &[], 10)
        .await
        .expect("browse");
    let titles: Vec<&str> = live.iter().map(kas_domain::MemoryRecord::title).collect();
    assert_eq!(titles, ["New", "Old"]);
    assert_eq!(live[0].id(), newest.id());
}

#[tokio::test]
async fn search_ui_counts_stay_when_a_kind_is_selected() {
    let fx = fixture().await;
    fx.service
        .remember(
            fx.project,
            Sender::User,
            NewRecord {
                kind: MemoryKind::Decision,
                title: "Pick RRF".into(),
                body: "sharedtoken decision body".into(),
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .expect("decision");
    fx.service
        .remember(
            fx.project,
            Sender::User,
            fact("A fact", "sharedtoken fact body", None),
        )
        .await
        .expect("fact");
    let page = fx
        .service
        .search_ui(
            fx.project,
            "sharedtoken".into(),
            vec![SearchKind::Fact],
            Some(50),
        )
        .await
        .expect("search");
    assert_eq!(page.hits.len(), 1);
    assert_eq!(page.hits[0].kind, SearchKind::Fact);
    let decision = count_of(&page.counts, SearchKind::Decision);
    let fact = count_of(&page.counts, SearchKind::Fact);
    assert_eq!(decision, 1);
    assert_eq!(fact, 1);
}

#[tokio::test]
async fn empty_query_browses_without_scores() {
    let fx = fixture().await;
    fx.service
        .remember(fx.project, Sender::User, fact("Browse me", "body", None))
        .await
        .expect("remember");
    let page = fx
        .service
        .search_ui(fx.project, "  ".into(), Vec::new(), None)
        .await
        .expect("browse");
    assert_eq!(page.hits.len(), 1);
    assert_eq!(page.hits[0].score, None);
    assert_eq!(count_of(&page.counts, SearchKind::Fact), 1);
    assert_eq!(count_of(&page.counts, SearchKind::Symbol), 0);
}

#[tokio::test]
async fn retire_of_superseded_is_invalid() {
    let fx = fixture().await;
    let first = fx
        .service
        .remember(fx.project, Sender::User, fact("Old", "body", None))
        .await
        .expect("remember");
    fx.service
        .supersede(fx.project, first.id(), "next".into(), Sender::User)
        .await
        .expect("supersede");
    let err = fx
        .service
        .retire(fx.project, first.id())
        .await
        .expect_err("retired");
    assert!(matches!(err, AppError::Domain(_)));
}

fn count_of(counts: &[(SearchKind, u32)], kind: SearchKind) -> u32 {
    counts
        .iter()
        .find(|(item, _)| *item == kind)
        .map_or(0, |(_, count)| *count)
}
