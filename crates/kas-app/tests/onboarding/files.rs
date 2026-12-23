//! `OnboardingService::search_files` ranks tracked paths for the composer `@` picker.

use crate::support::fixture;
use kas_app::AppError;

#[tokio::test]
async fn empty_query_lists_in_path_order_with_limit() {
    let fx = fixture().await;
    fx.files
        .set_tracked_paths(&["src/b.rs", "README.md", "src/a.rs"])
        .expect("tracked");
    let all = fx
        .service
        .search_files(fx.project, "", None)
        .await
        .expect("all");
    assert_eq!(all, ["README.md", "src/a.rs", "src/b.rs"]);
    let one = fx
        .service
        .search_files(fx.project, "  ", Some(1))
        .await
        .expect("one");
    assert_eq!(one, ["README.md"]);
}

#[tokio::test]
async fn file_name_matches_outrank_directory_and_subsequence_matches() {
    let fx = fixture().await;
    fx.files
        .set_tracked_paths(&[
            "composer/notes.txt",
            "src/ui/composer.tsx",
            "docs/c-o-m-p-o-s-e-r.md",
            "src/other.rs",
        ])
        .expect("tracked");
    let found = fx
        .service
        .search_files(fx.project, "Composer", None)
        .await
        .expect("found");
    assert_eq!(
        found,
        [
            "src/ui/composer.tsx",
            "composer/notes.txt",
            "docs/c-o-m-p-o-s-e-r.md"
        ]
    );
}

#[tokio::test]
async fn limit_is_capped_and_unknown_project_is_not_found() {
    let fx = fixture().await;
    let many: Vec<String> = (0..300).map(|n| format!("f{n:03}.rs")).collect();
    let refs: Vec<&str> = many.iter().map(String::as_str).collect();
    fx.files.set_tracked_paths(&refs).expect("tracked");
    let capped = fx
        .service
        .search_files(fx.project, "f", Some(10_000))
        .await
        .expect("capped");
    assert_eq!(capped.len(), 200);
    let missing = fx
        .service
        .search_files(
            "00000000-0000-0000-0000-000000000099"
                .parse::<kas_domain::ProjectId>()
                .expect("id"),
            "f",
            None,
        )
        .await;
    assert!(matches!(missing, Err(AppError::NotFound { .. })));
}
