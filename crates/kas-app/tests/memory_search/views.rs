//! Code-map budget and module-summary staleness.

use super::support::{
    dummy_repo, fixture, fixture_with_repo, sample_file, sample_symbol, save_symbols,
};
use kas_app::AppError;
use kas_app::ports::SummaryRepo;
use kas_domain::ModuleSummary;
use kas_domain::tokens;
use time::OffsetDateTime;

#[tokio::test]
async fn code_map_respects_budget_and_sets_truncated() {
    let fx = fixture().await;
    let first = sample_symbol("src/a.rs", "alpha", 0.9, "fn alpha()");
    let second = sample_symbol("src/b.rs", "beta", 0.8, "fn beta()");
    let file = sample_file("src/lib.rs", vec![first, second]);
    save_symbols(&fx, dummy_repo(), &file).await;
    let first_line = "src/a.rs:1 function fn alpha()";
    let budget = tokens::estimate(first_line);
    let slice = fx
        .service
        .code_map(fx.project, None, None, budget)
        .await
        .expect("code map");
    assert_eq!(slice.symbols.len(), 1);
    assert_eq!(slice.symbols[0].name, "alpha");
    assert!(slice.truncated);
    assert_eq!(slice.tokens, budget);
}

#[tokio::test]
async fn code_map_zero_budget_uses_default() {
    let fx = fixture().await;
    let symbols = vec![
        sample_symbol("src/a.rs", "alpha", 0.9, "fn alpha()"),
        sample_symbol("src/b.rs", "beta", 0.1, "fn beta()"),
    ];
    save_symbols(&fx, dummy_repo(), &sample_file("src/lib.rs", symbols)).await;
    let tight = fx
        .service
        .code_map(fx.project, None, None, 1)
        .await
        .expect("tight");
    let defaulted = fx
        .service
        .code_map(fx.project, None, None, 0)
        .await
        .expect("default");
    assert!(tight.symbols.is_empty(), "{:?}", tight.symbols);
    assert_eq!(defaulted.symbols.len(), 2);
    assert!(!defaulted.truncated);
}

#[tokio::test]
async fn module_summary_stale_when_tree_hash_changed() {
    let fx = fixture_with_repo().await;
    save_summary(&fx, "src", "aaa").await;
    fx.fakes.files.set_tree_hash("src", "bbb");
    let view = fx
        .service
        .module_summary(fx.project, "src")
        .await
        .expect("summary");
    assert!(view.stale);
}

#[tokio::test]
async fn module_summary_fresh_when_equal() {
    let fx = fixture_with_repo().await;
    save_summary(&fx, "src", "aaa").await;
    fx.fakes.files.set_tree_hash("src", "aaa");
    let view = fx
        .service
        .module_summary(fx.project, "src")
        .await
        .expect("summary");
    assert!(!view.stale);
}

#[tokio::test]
async fn module_summary_missing_is_not_found() {
    let fx = fixture().await;
    let err = fx
        .service
        .module_summary(fx.project, "src")
        .await
        .expect_err("missing");
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "module summary",
            ..
        }
    ));
}

async fn save_summary(fx: &super::support::Fixture, path: &str, hash: &str) {
    fx.fakes
        .summaries
        .save(&ModuleSummary {
            project: fx.project,
            repo: fx
                .deps
                .projects
                .get(fx.project)
                .await
                .expect("project")
                .expect("saved")
                .primary_repo()
                .expect("repo")
                .id(),
            path: path.into(),
            text: "module overview".into(),
            source_hash: hash.into(),
            generated_at: OffsetDateTime::UNIX_EPOCH,
        })
        .await
        .expect("save summary");
}
