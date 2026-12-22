//! Behaviour suite for [`ForgeClient`]: the fake and both real clients run it.
//!
//! The data it expects: account `octo-user`; issue 7 titled `labelled` with label `kas`;
//! pull request 3 (head `abc123`, mergeable) with an open thread `t-open` and a resolved
//! thread `t-done`; a failing check `unit` whose log is `line-one\nline-two\n`; and a merge
//! that returns `merge99` when the head is `abc123`.

use crate::AppError;
use crate::ports::{ForgeAuth, ForgeClient, NewPullRequest};
use kas_domain::{CiState, ForgeSlug, PrState, SecretValue};
use time::OffsetDateTime;

/// Runs the generic client checks with a valid `auth` (token `test-token`).
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(client: &dyn ForgeClient, auth: &ForgeAuth) {
    let slug = ForgeSlug::new("acme/widget").unwrap_or_else(|_| unreachable!("valid slug"));
    account_and_errors(client, auth).await;
    issues(client, auth, &slug).await;
    pull_requests(client, auth, &slug).await;
    threads(client, auth, &slug).await;
    ci(client, auth, &slug).await;
    merge(client, auth, &slug).await;
}

fn with_token(auth: &ForgeAuth, token: &str) -> ForgeAuth {
    ForgeAuth {
        token: SecretValue::new(token).unwrap_or_else(|_| unreachable!("non-empty token")),
        ..auth.clone()
    }
}

async fn account_and_errors(client: &dyn ForgeClient, auth: &ForgeAuth) {
    let account = client
        .verify(auth)
        .await
        .unwrap_or_else(|err| unreachable!("verify: {err}"));
    assert_eq!(account.login, "octo-user");
    assert_ne!(account.scopes, Vec::<String>::new());
    for token in ["bad-token", "scope-token"] {
        let err = client.verify(&with_token(auth, token)).await.err();
        let Some(AppError::Validation(text)) = err else {
            unreachable!("{token} must map to Validation");
        };
        assert!(!text.contains(token), "error text leaks the token");
    }
    let err = client.verify(&with_token(auth, "rate-token")).await.err();
    assert!(
        matches!(err, Some(AppError::Busy(_))),
        "rate limit must map to Busy"
    );
}

async fn issues(client: &dyn ForgeClient, auth: &ForgeAuth, slug: &ForgeSlug) {
    let found = client
        .list_issues(auth, slug, "kas", None)
        .await
        .unwrap_or_default();
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].number, found[0].title.as_str()), (7, "labelled"));
    assert_eq!(found[0].state, PrState::Open);
    assert!(found[0].labels.iter().any(|label| label == "kas"));
    let other = client
        .list_issues(auth, slug, "other", None)
        .await
        .unwrap_or_default();
    assert_eq!(other, Vec::new());
    let future = OffsetDateTime::UNIX_EPOCH + time::Duration::days(365 * 130);
    let newer = client
        .list_issues(auth, slug, "kas", Some(future))
        .await
        .unwrap_or_default();
    assert_eq!(newer, Vec::new(), "since filters out older issues");
    assert!(client.close_issue(auth, slug, 7, "done").await.is_ok());
}

async fn pull_requests(client: &dyn ForgeClient, auth: &ForgeAuth, slug: &ForgeSlug) {
    let pr = NewPullRequest {
        title: "Add widget".into(),
        body: "body".into(),
        head: "kas/task".into(),
        base: "main".into(),
    };
    let created = client
        .create_pr(auth, slug, &pr)
        .await
        .unwrap_or_else(|err| unreachable!("create: {err}"));
    assert_eq!((created.number, created.state), (8, PrState::Open));
    assert_eq!(created.head_sha, "def456");
    let loaded = client
        .get_pr(auth, slug, 3)
        .await
        .unwrap_or_else(|err| unreachable!("get: {err}"));
    assert_eq!(
        (loaded.head_sha.as_str(), loaded.state),
        ("abc123", PrState::Open)
    );
    assert_eq!(loaded.mergeable, Some(true));
    assert!(!loaded.merged);
    assert!(client.get_pr(auth, slug, 999).await.is_err());
}

async fn threads(client: &dyn ForgeClient, auth: &ForgeAuth, slug: &ForgeSlug) {
    let list = client.list_threads(auth, slug, 3).await.unwrap_or_default();
    let open = list.iter().find(|thread| thread.id == "t-open");
    let done = list.iter().find(|thread| thread.id == "t-done");
    assert_eq!(list.len(), 2);
    assert!(open.is_some_and(|thread| !thread.resolved && thread.body == "please fix"));
    assert!(open.is_some_and(
        |thread| thread.path.as_deref() == Some("src/lib.rs") && thread.line == Some(4)
    ));
    assert!(done.is_some_and(|thread| thread.resolved));
    assert!(
        client
            .reply_and_resolve(auth, slug, 3, "t-open", "Fixed")
            .await
            .is_ok()
    );
}

async fn ci(client: &dyn ForgeClient, auth: &ForgeAuth, slug: &ForgeSlug) {
    let status = client
        .ci_status(auth, slug, "abc123")
        .await
        .unwrap_or_else(|err| unreachable!("ci: {err}"));
    assert_eq!(
        status.state,
        CiState::Failure {
            checks: vec!["unit".into()]
        }
    );
    let Some(check) = status.checks.iter().find(|check| check.name == "unit") else {
        unreachable!("unit check is listed");
    };
    let full = client
        .ci_log_tail(auth, slug, &check.log_ref, 1024)
        .await
        .unwrap_or_default();
    assert!(full.is_some_and(|text| text.contains("line-one") && text.contains("line-two")));
    let capped = client
        .ci_log_tail(auth, slug, &check.log_ref, 8)
        .await
        .unwrap_or_default();
    assert!(capped.is_some_and(|text| text.len() <= 8 && text.ends_with("two\n")));
    let none = client
        .ci_status(auth, slug, "0000000")
        .await
        .unwrap_or_else(|err| unreachable!("ci: {err}"));
    assert_eq!(none.state, CiState::None);
    let missing = crate::ports::ForgeCheckRef {
        id: "999999".into(),
    };
    assert_eq!(
        client
            .ci_log_tail(auth, slug, &missing, 8)
            .await
            .unwrap_or_default(),
        None
    );
}

async fn merge(client: &dyn ForgeClient, auth: &ForgeAuth, slug: &ForgeSlug) {
    let merged = client.merge_pr(auth, slug, 3, "abc123").await;
    assert_eq!(
        merged.ok(),
        Some(crate::ports::MergeResult::Merged {
            sha: "merge99".into()
        })
    );
    let stale = client.merge_pr(auth, slug, 3, "stale").await;
    assert_eq!(stale.ok(), Some(crate::ports::MergeResult::HeadChanged));
    assert!(client.delete_branch(auth, slug, "kas/task").await.is_ok());
}

#[cfg(test)]
mod fake_suite {
    use super::run;
    use crate::ports::ForgeAuth;
    use crate::testing::FakeForge;
    use kas_domain::{ForgeKind, SecretValue};

    #[tokio::test]
    async fn fake_forge_suite() {
        let fake = FakeForge::new();
        fake.seed_suite();
        let auth = ForgeAuth {
            kind: ForgeKind::GitHub,
            api_base: url::Url::parse("https://forge.example")
                .unwrap_or_else(|_| unreachable!("url")),
            token: SecretValue::new("test-token").unwrap_or_else(|_| unreachable!("token")),
        };
        run(&fake, &auth).await;
    }
}
