//! `GitHubClient` against the loopback mock: generic suite plus GitHub-specific cases.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::match_same_arms)]

mod common;

use common::{Answer, Mock, Seen, fixture, merge_outcome, token_gate};
use kas_app::AppError;
use kas_app::ports::{ForgeClient, MergeResult};
use kas_app::testing::suites::forge_client;
use kas_domain::{ForgeKind, ForgeSlug};
use kas_forge::GitHubClient;

fn route(seen: &Seen) -> Answer {
    if let Some(answer) = token_gate(seen) {
        return answer;
    }
    let method = seen.method.as_str();
    match (method, seen.path.as_str()) {
        ("GET", "/user") => {
            Answer::json(fixture!("github/user.json")).header("x-oauth-scopes", "repo, read:org")
        }
        ("GET", "/repos/acme/widget/issues") if seen.query_has("labels=kas") => {
            Answer::json(fixture!("github/issues.json"))
        }
        ("GET", "/repos/acme/widget/issues") => Answer::json("[]"),
        ("POST", "/repos/acme/widget/issues/7/comments") => Answer::status(201).body("{}"),
        ("PATCH", "/repos/acme/widget/issues/7") => Answer::json("{}"),
        ("POST", "/repos/acme/widget/pulls") => {
            Answer::status(201).body(fixture!("github/pull_8.json"))
        }
        ("GET", "/repos/acme/widget/pulls/3") => Answer::json(fixture!("github/pull_3.json")),
        ("POST", "/graphql") if seen.body.contains("resolveReviewThread") => {
            Answer::json("{\"data\":{}}")
        }
        ("POST", "/graphql") => Answer::json(fixture!("github/threads.json")),
        ("GET", "/repos/acme/widget/commits/abc123/check-runs") => {
            Answer::json(fixture!("github/check_runs.json"))
        }
        ("GET", "/repos/acme/widget/commits/abc123/status") => {
            Answer::json(fixture!("github/status.json"))
        }
        ("GET", path) if path.ends_with("/check-runs") => {
            Answer::json(fixture!("github/check_runs_empty.json"))
        }
        ("GET", path) if path.ends_with("/status") => Answer::json(fixture!("github/status.json")),
        ("GET", "/repos/acme/widget/check-runs/101") => {
            Answer::json(fixture!("github/check_run_101.json"))
        }
        ("PUT", "/repos/acme/widget/pulls/3/merge") if seen.body.contains("\"abc123\"") => {
            Answer::json(fixture!("github/merged.json"))
        }
        ("PUT", "/repos/acme/widget/pulls/3/merge") => Answer::message(
            409,
            "Head branch was modified. Review and try the merge again.",
        ),
        ("DELETE", "/repos/acme/widget/git/refs/heads/kas/task") => Answer::status(204),
        _ => Answer::message(404, "Not Found"),
    }
}

#[tokio::test]
async fn github_client_passes_the_generic_suite() {
    let mock = Mock::start(route).await;
    let client = GitHubClient::for_loopback_tests().unwrap();
    forge_client::run(&client, &mock.auth(ForgeKind::GitHub, "test-token")).await;
}

#[tokio::test]
async fn github_requests_use_bearer_auth_and_merge_commit() {
    let mock = Mock::start(route).await;
    let client = GitHubClient::for_loopback_tests().unwrap();
    let auth = mock.auth(ForgeKind::GitHub, "test-token");
    let slug = ForgeSlug::new("acme/widget").unwrap();
    client.merge_pr(&auth, &slug, 3, "abc123").await.unwrap();
    let seen = mock.requests();
    assert_eq!(
        seen[0].headers.get("authorization").unwrap(),
        "Bearer test-token"
    );
    assert!(seen[0].body.contains("\"merge_method\":\"merge\""));
    assert!(seen[0].body.contains("\"sha\":\"abc123\""));
}

#[tokio::test]
async fn github_not_mergeable_carries_the_reason() {
    let mock = Mock::start(|_| Answer::message(405, "Pull Request is not mergeable")).await;
    let client = GitHubClient::for_loopback_tests().unwrap();
    let result = merge_outcome(&client, &mock.auth(ForgeKind::GitHub, "test-token")).await;
    assert_eq!(
        result,
        MergeResult::NotMergeable {
            reason: "Pull Request is not mergeable".into()
        }
    );
}

#[tokio::test]
async fn github_graphql_errors_are_validation_errors() {
    let mock =
        Mock::start(|_| Answer::json("{\"errors\":[{\"message\":\"Could not resolve\"}]}")).await;
    let client = GitHubClient::for_loopback_tests().unwrap();
    let slug = ForgeSlug::new("acme/widget").unwrap();
    let err = client
        .list_threads(&mock.auth(ForgeKind::GitHub, "test-token"), &slug, 3)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(text) if text.contains("Could not resolve")));
}

#[tokio::test]
async fn github_enterprise_graphql_lives_beside_v3() {
    let mock = Mock::start(|_| Answer::json(fixture!("github/threads.json"))).await;
    let client = GitHubClient::for_loopback_tests().unwrap();
    let mut auth = mock.auth(ForgeKind::GitHub, "test-token");
    auth.api_base = url::Url::parse(&format!("{}api/v3", mock.base)).unwrap();
    let slug = ForgeSlug::new("acme/widget").unwrap();
    client.list_threads(&auth, &slug, 3).await.unwrap();
    let paths: Vec<_> = mock.requests().into_iter().map(|seen| seen.path).collect();
    assert_eq!(paths, ["/api/graphql"]);
}

#[tokio::test]
async fn github_rejects_a_gitlab_connection() {
    let mock = Mock::start(route).await;
    let client = GitHubClient::for_loopback_tests().unwrap();
    let err = client
        .verify(&mock.auth(ForgeKind::GitLab, "test-token"))
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(_)));
}
