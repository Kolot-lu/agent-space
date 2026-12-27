//! Bottom-up summary builder on fakes.

use super::support::{fixture, save_file, save_summary, set_hash, summary_chunk};

struct RootHash {
    primary: std::path::PathBuf,
}

#[async_trait::async_trait]
impl kas_app::ports::RepoFiles for RootHash {
    async fn tracked(
        &self,
        _root: &std::path::Path,
    ) -> kas_app::AppResult<Vec<(String, kas_domain::BlobHash)>> {
        Ok(Vec::new())
    }

    async fn read(
        &self,
        _root: &std::path::Path,
        _path: &str,
        _max_bytes: u64,
    ) -> kas_app::AppResult<Option<String>> {
        Ok(None)
    }

    async fn tree_hash(
        &self,
        root: &std::path::Path,
        _dir: &str,
    ) -> kas_app::AppResult<Option<String>> {
        if root == self.primary {
            Ok(Some("primary-hash".into()))
        } else {
            Ok(Some("other-hash".into()))
        }
    }
}

#[tokio::test]
async fn summary_hash_comes_from_the_flagged_primary_repo() {
    let fx = fixture().await;
    let other = kas_domain::test_support::abs_path("summary-primary-other");
    let mut stored = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let first_path = stored.primary_repo().unwrap().path().to_path_buf();
    let other_id = kas_domain::RepoId::from_uuid(uuid::Uuid::from_u128(66));
    let sidecar = kas_domain::Repo::new(
        other_id,
        stored.id(),
        kas_domain::RepoName::new("sidecar").unwrap(),
        other.clone(),
        String::from("trunk"),
        None,
        Vec::new(),
    )
    .unwrap();
    let mut repos = stored.repos().to_vec();
    repos.insert(0, sidecar);
    stored.set_repos(repos).unwrap();
    stored.set_primary_repo(other_id).unwrap();
    fx.deps.projects.save(&stored).await.unwrap();
    let fakes = kas_app::testing::MemoryFakes::new();
    let mut memory = fakes.deps();
    memory.files = std::sync::Arc::new(RootHash {
        primary: other.clone(),
    });
    let service = kas_app::services::MemoryService::new(fx.deps.clone(), memory);
    let view = service
        .refresh_summary(fx.project, "src")
        .await
        .expect("refresh");
    assert_eq!(view.summary.source_hash, "primary-hash");
    assert_ne!(first_path, other);
}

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

/// Root, `crates`, and forty folders that each hold a `src`: far more than one refresh may call.
async fn many_folders() -> super::support::Fixture {
    let fx = fixture().await;
    set_hash(&fx, "", "root");
    set_hash(&fx, "crates", "hc");
    for index in 0..40 {
        let folder = format!("crates/m{index:02}");
        save_file(&fx, &format!("{folder}/src/lib.rs"), "fn item()").await;
        set_hash(&fx, &folder, &format!("h{index:02}"));
        set_hash(&fx, &format!("{folder}/src"), &format!("s{index:02}"));
    }
    fx
}

#[tokio::test]
async fn first_refresh_writes_the_overview_and_later_ones_finish_the_folders() {
    let fx = many_folders().await;
    let mut calls_before = 0;
    let mut runs = 0;
    loop {
        let view = fx
            .service
            .refresh_summary(fx.project, "")
            .await
            .expect("refresh");
        let calls = fx.fakes.summarizer.paths();
        assert_eq!(view.summary.path, "");
        assert!(calls.len() - calls_before <= 30, "run {runs}");
        assert_eq!(calls.last().map(String::as_str), Some(""), "run {runs}");
        calls_before = calls.len();
        runs += 1;
        let shown = fx
            .service
            .module_summary(fx.project, "")
            .await
            .expect("overview");
        assert_eq!(shown.stale, view.stale, "run {runs}");
        if !view.stale {
            break;
        }
        assert!(runs < 6, "no end after {runs} runs");
    }
    assert!(runs > 1);
    for index in 0..40 {
        for path in [
            format!("crates/m{index:02}"),
            format!("crates/m{index:02}/src"),
        ] {
            let shown = fx.service.module_summary(fx.project, &path).await;
            assert!(shown.is_ok_and(|view| !view.stale), "{path}");
        }
    }
    fx.service
        .refresh_summary(fx.project, "")
        .await
        .expect("cached");
    assert_eq!(fx.fakes.summarizer.paths().len(), calls_before);
}

#[tokio::test]
async fn folders_left_out_give_the_overview_only_a_few_lines() {
    let fx = fixture().await;
    set_hash(&fx, "", "root");
    for index in 0..35 {
        let folder = format!("m{index:02}");
        for file in 0..9 {
            save_file(&fx, &format!("{folder}/f{file}.rs"), "fn item()").await;
        }
        set_hash(&fx, &folder, &format!("h{index:02}"));
    }
    fx.service
        .refresh_summary(fx.project, "")
        .await
        .expect("overview");
    let calls = fx.fakes.summarizer.calls();
    let overview = &calls.last().expect("overview call").input;
    let of_last = overview.matches("m34/f").count();
    // Five lines stand in for the folder; the overview's own symbol list may repeat one.
    assert!((1..=6).contains(&of_last), "{of_last}: {overview}");
}

const CHAT: &str = "You didn't name a module, so tell me which one you meant.";

#[tokio::test]
async fn a_chat_reply_is_asked_for_again() {
    let fx = fixture().await;
    set_hash(&fx, "", "root");
    fx.fakes
        .summarizer
        .reply_with(&[CHAT, "An app that coordinates agents."]);
    let view = fx
        .service
        .refresh_summary(fx.project, "")
        .await
        .expect("overview");
    assert_eq!(view.summary.text, "An app that coordinates agents.");
    assert_eq!(fx.fakes.summarizer.calls().len(), 2);
}

#[tokio::test]
async fn two_chat_replies_keep_the_previous_summary() {
    let fx = fixture().await;
    set_hash(&fx, "", "new");
    save_summary(&fx, "", "The previous overview.", "old").await;
    fx.fakes.summarizer.reply_with(&[CHAT, CHAT]);
    assert!(fx.service.refresh_summary(fx.project, "").await.is_err());
    assert_eq!(fx.fakes.summarizer.calls().len(), 2);
    let kept = fx
        .service
        .module_summary(fx.project, "")
        .await
        .expect("previous");
    assert_eq!(kept.summary.text, "The previous overview.");
    assert!(kept.stale);
}

#[tokio::test]
async fn a_stored_chat_reply_reads_as_missing_and_is_rebuilt() {
    let fx = fixture().await;
    set_hash(&fx, "", "root");
    save_summary(&fx, "", CHAT, "root").await;
    let hidden = fx.service.module_summary(fx.project, "").await;
    assert!(matches!(hidden, Err(kas_app::AppError::NotFound { .. })));
    fx.service
        .refresh_summary(fx.project, "")
        .await
        .expect("rebuilt");
    let shown = fx
        .service
        .module_summary(fx.project, "")
        .await
        .expect("overview");
    assert!(!shown.stale);
    assert_ne!(shown.summary.text, CHAT);
}

/// A service on the fixture's fakes whose clock the test moves.
fn timed_service(
    fx: &super::support::Fixture,
) -> (
    kas_app::services::MemoryService,
    std::sync::Arc<kas_app::testing::FixedClock>,
) {
    let clock = std::sync::Arc::new(kas_app::testing::FixedClock::new(
        time::OffsetDateTime::UNIX_EPOCH,
    ));
    let mut deps = fx.deps.clone();
    deps.clock = std::sync::Arc::clone(&clock) as std::sync::Arc<dyn kas_app::ports::Clock>;
    let service = kas_app::services::MemoryService::new(deps, fx.fakes.deps());
    (service, clock)
}

#[tokio::test]
async fn a_tree_refused_twice_is_left_alone_for_six_hours_or_until_it_changes() {
    let fx = fixture().await;
    let (service, clock) = timed_service(&fx);
    set_hash(&fx, "", "one");
    fx.fakes.summarizer.reply_with(&[CHAT, CHAT, CHAT, CHAT]);
    let refresh = async || service.refresh_summary(fx.project, "").await;
    let calls = || fx.fakes.summarizer.calls().len();

    assert!(refresh().await.is_err());
    assert_eq!(calls(), 2);
    assert!(refresh().await.is_err());
    clock.advance(std::time::Duration::from_secs(6 * 60 * 60 - 1));
    assert!(refresh().await.is_err());
    assert_eq!(calls(), 2);

    clock.advance(std::time::Duration::from_secs(1));
    assert!(refresh().await.is_err());
    assert_eq!(calls(), 4);

    set_hash(&fx, "", "two");
    refresh().await.expect("changed tree");
    assert_eq!(calls(), 5);
}

#[tokio::test]
async fn a_paused_folder_costs_its_parent_no_call() {
    let fx = fixture().await;
    save_file(&fx, "src/lib.rs", "fn alpha()").await;
    set_hash(&fx, "src", "s");
    set_hash(&fx, "", "one");
    fx.fakes.summarizer.reply_with(&[CHAT, CHAT]);
    fx.service
        .refresh_summary(fx.project, "")
        .await
        .expect("overview");
    set_hash(&fx, "", "two");
    fx.service
        .refresh_summary(fx.project, "")
        .await
        .expect("overview again");
    assert_eq!(fx.fakes.summarizer.paths(), ["src", "src", "", ""]);
}
