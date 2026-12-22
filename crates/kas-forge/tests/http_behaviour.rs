//! Shared HTTP behaviour: `ETag` cache, redirects, rate limits, error texts, https only.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::match_same_arms)]

mod common;

use common::{Answer, Mock, fixture};
use kas_app::AppError;
use kas_app::ports::ForgeClient;
use kas_domain::{ForgeKind, ForgeSlug};
use kas_forge::GitHubClient;

const SEEDED: &str = "seed-secret-token-xyz";

async fn verify_error(mock: &Mock) -> AppError {
    let auth = mock.auth(ForgeKind::GitHub, "test-token");
    client().verify(&auth).await.unwrap_err()
}

async fn strict_verify_error(mock: &Mock) -> AppError {
    let auth = mock.auth(ForgeKind::GitHub, "test-token");
    GitHubClient::new()
        .unwrap()
        .verify(&auth)
        .await
        .unwrap_err()
}

fn client() -> GitHubClient {
    GitHubClient::for_loopback_tests().unwrap()
}

#[tokio::test]
async fn second_identical_request_sends_if_none_match_and_uses_the_cache() {
    let mock = Mock::start(|seen| {
        if seen
            .headers
            .get("if-none-match")
            .is_some_and(|v| v == "\"v1\"")
        {
            Answer::status(304)
        } else {
            Answer::json(fixture!("github/user.json"))
                .header("etag", "\"v1\"")
                .header("x-oauth-scopes", "repo")
        }
    })
    .await;
    let auth = mock.auth(ForgeKind::GitHub, "test-token");
    let shared = client();
    let one = shared.verify(&auth).await.unwrap();
    let two = shared.verify(&auth).await.unwrap();
    assert_eq!(one.login, "octo-user");
    assert_eq!((one.login, one.scopes), (two.login, two.scopes));
    let seen = mock.requests();
    assert_eq!(seen.len(), 2);
    assert!(seen[0].headers.get("if-none-match").is_none());
    assert_eq!(seen[1].headers.get("if-none-match").unwrap(), "\"v1\"");
}

#[tokio::test]
async fn cache_is_not_shared_between_tokens() {
    let mock = Mock::start(|seen| {
        if seen.headers.get("if-none-match").is_some() {
            Answer::status(304)
        } else {
            Answer::json(fixture!("github/user.json")).header("etag", "\"v1\"")
        }
    })
    .await;
    let shared = client();
    shared
        .verify(&mock.auth(ForgeKind::GitHub, "token-a"))
        .await
        .unwrap();
    shared
        .verify(&mock.auth(ForgeKind::GitHub, "token-b"))
        .await
        .unwrap();
    assert!(mock.requests()[1].headers.get("if-none-match").is_none());
}

#[tokio::test]
async fn redirects_are_refused_and_not_followed() {
    let mock =
        Mock::start(|_| Answer::status(302).header("location", "https://evil.example/steal")).await;
    let err = verify_error(&mock).await;
    assert!(
        matches!(&err, AppError::Validation(text) if text.contains("redirect")),
        "{err}"
    );
    assert_eq!(mock.requests().len(), 1);
}

#[tokio::test]
async fn rate_limits_map_to_busy() {
    let reset = (std::time::SystemTime::now() + std::time::Duration::from_secs(90))
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string();
    let limited = Mock::start(move |_| {
        Answer::message(403, "API rate limit exceeded")
            .header("x-ratelimit-remaining", "0")
            .header("x-ratelimit-reset", &reset)
    })
    .await;
    let err = verify_error(&limited).await;
    assert!(
        matches!(&err, AppError::Busy(text) if text.contains("retry after")),
        "{err}"
    );
    let retry =
        Mock::start(|_| Answer::message(429, "slow down").header("retry-after", "12")).await;
    let err = verify_error(&retry).await;
    assert!(matches!(err, AppError::Busy(text) if text.contains("12s")));
}

#[tokio::test]
async fn status_codes_map_to_clear_messages() {
    for (status, needle) in [(401, "invalid"), (403, "repo scope"), (404, "not found")] {
        let mock = Mock::start(move |_| Answer::message(status, "x")).await;
        let err = verify_error(&mock).await;
        assert!(
            matches!(&err, AppError::Validation(text) if text.contains(needle)),
            "{status}: {err}"
        );
    }
    let mock = Mock::start(|_| Answer::status(502)).await;
    let err = verify_error(&mock).await;
    assert!(matches!(err, AppError::Provider(_)));
}

#[tokio::test]
async fn the_token_never_appears_in_error_texts() {
    let echo = format!("token {SEEDED} was rejected");
    for status in [400_u16, 401, 403, 404, 422, 500, 429] {
        let text = echo.clone();
        let mock = Mock::start(move |_| Answer::message(status, &text)).await;
        let err = client()
            .verify(&mock.auth(ForgeKind::GitHub, SEEDED))
            .await
            .unwrap_err();
        assert!(!err.to_string().contains(SEEDED), "status {status}: {err}");
        assert!(!format!("{err:?}").contains(SEEDED));
    }
}

#[tokio::test]
async fn plain_http_is_refused_by_the_strict_client() {
    let mock = Mock::start(|_| Answer::json(fixture!("github/user.json"))).await;
    let err = strict_verify_error(&mock).await;
    assert!(
        matches!(&err, AppError::Validation(text) if text.contains("https")),
        "{err}"
    );
    assert!(mock.requests().is_empty());
}

#[tokio::test]
async fn non_loopback_http_is_refused_even_by_the_test_client() {
    let mock = Mock::start(|_| Answer::json("{}")).await;
    let mut auth = mock.auth(ForgeKind::GitHub, "test-token");
    auth.api_base = url::Url::parse("http://forge.example").unwrap();
    assert!(client().verify(&auth).await.is_err());
}

#[tokio::test]
async fn list_pages_follow_next_links_on_the_same_host_only() {
    let mock = Mock::start(|seen| {
        if seen.query_has("page=2") {
            return Answer::json(r#"[{"number":8,"title":"second","body":"","labels":[{"name":"kas"}],"state":"open","html_url":"u","updated_at":"1970-01-01T00:00:00Z"}]"#);
        }
        let first = fixture!("github/issues.json");
        let link = format!("<http://{}/repos/acme/widget/issues?page=2>; rel=\"next\"", seen.headers.get("host").unwrap().to_str().unwrap());
        Answer::json(first).header("link", &link)
    })
    .await;
    let slug = ForgeSlug::new("acme/widget").unwrap();
    let issues = client()
        .list_issues(
            &mock.auth(ForgeKind::GitHub, "test-token"),
            &slug,
            "kas",
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        issues.iter().map(|issue| issue.number).collect::<Vec<_>>(),
        vec![7, 8]
    );
    let foreign = Mock::start(|_| {
        Answer::json("[]").header("link", "<http://other.example/x?page=2>; rel=\"next\"")
    })
    .await;
    let none = client()
        .list_issues(
            &foreign.auth(ForgeKind::GitHub, "test-token"),
            &slug,
            "kas",
            None,
        )
        .await
        .unwrap();
    assert_eq!(none, Vec::new());
    assert_eq!(foreign.requests().len(), 1);
}

#[tokio::test]
async fn missing_ci_log_is_none_and_bad_refs_are_ignored() {
    let mock = Mock::start(|_| Answer::message(404, "Not Found")).await;
    let slug = ForgeSlug::new("acme/widget").unwrap();
    let auth = mock.auth(ForgeKind::GitHub, "test-token");
    let missing = kas_app::ports::ForgeCheckRef { id: "55".into() };
    assert_eq!(
        client()
            .ci_log_tail(&auth, &slug, &missing, 100)
            .await
            .unwrap(),
        None
    );
    let hostile = kas_app::ports::ForgeCheckRef {
        id: "../../user".into(),
    };
    assert_eq!(
        client()
            .ci_log_tail(&auth, &slug, &hostile, 100)
            .await
            .unwrap(),
        None
    );
    assert_eq!(mock.requests().len(), 1);
}
