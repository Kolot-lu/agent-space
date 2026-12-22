//! `GitLabClient` against the loopback mock: generic suite plus GitLab-specific cases.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::match_same_arms)]

mod common;

use common::{Answer, Mock, Seen, fixture, merge_outcome, token_gate};
use kas_app::ports::{self, ForgeClient};
use kas_app::testing::suites::forge_client;
use kas_domain::{ForgeKind, ForgeSlug};
use kas_forge::GitLabClient;

const P: &str = "/api/v4/projects/acme%2Fwidget";

fn route(seen: &Seen) -> Answer {
    if let Some(answer) = token_gate(seen) {
        return answer;
    }
    let path = seen.path.strip_prefix(P).unwrap_or(seen.path.as_str());
    match (seen.method.as_str(), path) {
        ("GET", "/api/v4/user") => Answer::json(fixture!("gitlab/user.json")),
        ("GET", "/api/v4/personal_access_tokens/self") => {
            Answer::json(fixture!("gitlab/token_self.json"))
        }
        ("GET", "/issues") if seen.query_has("labels=kas") => {
            Answer::json(fixture!("gitlab/issues.json"))
        }
        ("GET", "/issues") => Answer::json("[]"),
        ("POST", "/issues/7/notes") => Answer::status(201).body("{}"),
        ("PUT", "/issues/7") if seen.body.contains("\"close\"") => Answer::json("{}"),
        ("POST", "/merge_requests") => Answer::status(201).body(fixture!("gitlab/mr_8.json")),
        ("GET", "/merge_requests/3") => Answer::json(fixture!("gitlab/mr_3.json")),
        ("GET", "/merge_requests/3/discussions") => {
            Answer::json(fixture!("gitlab/discussions.json"))
        }
        ("POST", "/merge_requests/3/discussions/t-open/notes") => Answer::status(201).body("{}"),
        ("PUT", "/merge_requests/3/discussions/t-open") if seen.body.contains("true") => {
            Answer::json("{}")
        }
        ("GET", "/pipelines") if seen.query_has("sha=abc123") => {
            Answer::json(fixture!("gitlab/pipelines.json"))
        }
        ("GET", "/pipelines") => Answer::json("[]"),
        ("GET", "/pipelines/900/jobs") => Answer::json(fixture!("gitlab/jobs.json")),
        ("GET", "/jobs/301/trace") => Answer::text(fixture!("gitlab/trace_301.txt")),
        ("PUT", "/merge_requests/3/merge") if seen.body.contains("\"abc123\"") => {
            Answer::json(fixture!("gitlab/mr_merged.json"))
        }
        ("PUT", "/merge_requests/3/merge") => {
            Answer::message(409, "SHA does not match HEAD of source branch")
        }
        ("DELETE", "/repository/branches/kas%2Ftask") => Answer::status(204),
        _ => Answer::message(404, "404 Not found"),
    }
}

#[tokio::test]
async fn gitlab_client_passes_the_generic_suite() {
    let mock = Mock::start(route).await;
    let client = GitLabClient::for_loopback_tests().unwrap();
    forge_client::run(&client, &mock.auth(ForgeKind::GitLab, "test-token")).await;
}

#[tokio::test]
async fn gitlab_uses_private_token_and_an_encoded_project_path() {
    let mock = Mock::start(route).await;
    let client = GitLabClient::for_loopback_tests().unwrap();
    let slug = ForgeSlug::new("acme/widget").unwrap();
    client
        .get_pr(&mock.auth(ForgeKind::GitLab, "test-token"), &slug, 3)
        .await
        .unwrap();
    let seen = mock.requests();
    assert_eq!(seen[0].headers.get("private-token").unwrap(), "test-token");
    assert_eq!(seen[0].path, format!("{P}/merge_requests/3"));
}

#[tokio::test]
async fn gitlab_subgroup_paths_stay_one_encoded_segment() {
    let mock = Mock::start(|_| Answer::json(fixture!("gitlab/mr_3.json"))).await;
    let client = GitLabClient::for_loopback_tests().unwrap();
    let slug = ForgeSlug::new("group/sub/name").unwrap();
    client
        .get_pr(&mock.auth(ForgeKind::GitLab, "test-token"), &slug, 3)
        .await
        .unwrap();
    assert_eq!(
        mock.requests()[0].path,
        "/api/v4/projects/group%2Fsub%2Fname/merge_requests/3"
    );
}

#[tokio::test]
async fn gitlab_thread_urls_point_at_the_note() {
    let mock = Mock::start(route).await;
    let client = GitLabClient::for_loopback_tests().unwrap();
    let slug = ForgeSlug::new("acme/widget").unwrap();
    let threads = client
        .list_threads(&mock.auth(ForgeKind::GitLab, "test-token"), &slug, 3)
        .await
        .unwrap();
    assert!(
        threads[0]
            .url
            .ends_with("/acme/widget/-/merge_requests/3#note_11")
    );
}

#[tokio::test]
async fn gitlab_not_mergeable_carries_the_reason() {
    let mock = Mock::start(|_| Answer::message(405, "Method Not Allowed")).await;
    let client = GitLabClient::for_loopback_tests().unwrap();
    let result = merge_outcome(&client, &mock.auth(ForgeKind::GitLab, "test-token")).await;
    assert_eq!(
        result,
        ports::MergeResult::NotMergeable {
            reason: "Method Not Allowed".into()
        }
    );
}

#[tokio::test]
async fn gitlab_rejects_a_github_connection() {
    let mock = Mock::start(route).await;
    let client = GitLabClient::for_loopback_tests().unwrap();
    let err = client
        .verify(&mock.auth(ForgeKind::GitHub, "test-token"))
        .await
        .unwrap_err();
    assert!(matches!(err, kas_app::AppError::Validation(_)));
}
