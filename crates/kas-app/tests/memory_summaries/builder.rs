//! Bottom-up summary builder on fakes.

use super::support::{fixture, save_file, save_summary, set_hash, summary_chunk};

#[tokio::test]
async fn fresh_summary_skips_the_summarizer() {
    let fx = fixture().await;
    set_hash(&fx, "src", "aaa");
    save_summary(&fx, "src", "cached src", "aaa").await;
    let view = fx
        .service
        .refresh_summary(fx.project, "src")
        .await
        .expect("refresh");
    assert_eq!(view.summary.text, "cached src");
    assert!(!view.stale);
    assert_eq!(fx.fakes.summarizer.paths(), Vec::<String>::new());
}

#[tokio::test]
async fn stale_summary_is_rebuilt_with_the_new_hash() {
    let fx = fixture().await;
    save_file(&fx, "src/lib.rs", "fn alpha()").await;
    save_summary(&fx, "src", "old src", "old").await;
    set_hash(&fx, "src", "new");
    let view = fx
        .service
        .refresh_summary(fx.project, "src")
        .await
        .expect("refresh");
    assert_eq!(view.summary.source_hash, "new");
    assert_eq!(fx.fakes.summarizer.paths(), vec!["src".to_owned()]);
    assert!(summary_chunk(&fx, "src", "new").await.is_some());
}

#[tokio::test]
async fn child_folders_are_summarized_before_the_parent() {
    let fx = fixture().await;
    save_file(&fx, "src/a/lib.rs", "fn a()").await;
    save_file(&fx, "src/b/lib.rs", "fn b()").await;
    save_file(&fx, "src/lib.rs", "fn root()").await;
    set_hash(&fx, "src/a", "ha");
    set_hash(&fx, "src/b", "hb");
    set_hash(&fx, "src", "hs");
    fx.service
        .refresh_summary(fx.project, "src")
        .await
        .expect("refresh");
    assert_eq!(
        fx.fakes.summarizer.paths(),
        vec!["src/a".to_owned(), "src/b".to_owned(), "src".to_owned()]
    );
}

#[tokio::test]
async fn summarize_calls_stop_at_thirty() {
    let fx = fixture().await;
    set_hash(&fx, "src", "hs");
    for index in 0..40 {
        let folder = format!("src/m{index:02}");
        save_file(&fx, &format!("{folder}/lib.rs"), "fn item()").await;
        set_hash(&fx, &folder, &format!("h{index:02}"));
    }
    fx.service
        .refresh_summary(fx.project, "src")
        .await
        .expect("refresh");
    assert!(
        fx.fakes.summarizer.calls().len() <= 30,
        "{}",
        fx.fakes.summarizer.calls().len()
    );
}

#[tokio::test]
async fn overview_uses_top_level_summaries() {
    let fx = fixture().await;
    save_file(&fx, "src/lib.rs", "fn alpha()").await;
    save_file(&fx, "crates/lib.rs", "fn beta()").await;
    set_hash(&fx, "src", "hs");
    set_hash(&fx, "crates", "hc");
    set_hash(&fx, "", "root");
    fx.service
        .refresh_summary(fx.project, "")
        .await
        .expect("overview");
    let calls = fx.fakes.summarizer.calls();
    let overview = calls.last().expect("overview call");
    assert_eq!(overview.path, "");
    assert_eq!(overview.max_words, 200);
    assert!(
        overview.input.contains("summary of src:"),
        "{}",
        overview.input
    );
    assert!(
        overview.input.contains("summary of crates:"),
        "{}",
        overview.input
    );
}
