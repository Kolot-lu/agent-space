//! GitHub REST v3 client plus GraphQL review threads.

mod ci;
mod graphql;
mod types;

use crate::http::{Http, Request, join, join_query};
use crate::text::{encode_segment, format_time, parse_json};
use kas_app::ports::{
    ForgeAccount, ForgeAuth, ForgeCheckRef, ForgeCi, ForgeClient, ForgeIssue, ForgePr, ForgeThread,
    MergeResult, NewPullRequest,
};
use kas_app::{AppError, AppResult};
use kas_domain::{ForgeKind, ForgeSlug};
use reqwest::Method;
use serde_json::json;
use time::OffsetDateTime;
use types::{Issue, MergeBody, Pull, User};

/// GitHub.com and GitHub Enterprise client.
pub struct GitHubClient {
    http: Http,
}

client_constructors!(GitHubClient);

impl GitHubClient {
    fn check_kind(auth: &ForgeAuth) -> AppResult<()> {
        if auth.kind == ForgeKind::GitHub {
            Ok(())
        } else {
            Err(AppError::Validation(
                "connection is not a GitHub connection".into(),
            ))
        }
    }

    async fn get_pull(
        &self,
        auth: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
    ) -> AppResult<ForgePr> {
        let url = join(&auth.api_base, &format!("repos/{slug}/pulls/{number}"))?;
        let reply = self.http.send(Request::get(auth, url)).await?;
        Ok(parse_json::<Pull>(&reply.body)?.into())
    }
}

#[async_trait::async_trait]
impl ForgeClient for GitHubClient {
    async fn verify(&self, conn: &ForgeAuth) -> AppResult<ForgeAccount> {
        Self::check_kind(conn)?;
        let reply = self
            .http
            .send(Request::get(conn, join(&conn.api_base, "user")?))
            .await?;
        let user: User = parse_json(&reply.body)?;
        let scopes = reply
            .headers
            .get("x-oauth-scopes")
            .and_then(|value| value.to_str().ok())
            .map_or_else(Vec::new, |text| {
                text.split(',')
                    .map(|scope| scope.trim().to_owned())
                    .filter(|scope| !scope.is_empty())
                    .collect()
            });
        Ok(ForgeAccount {
            login: user.login,
            scopes,
        })
    }

    async fn list_issues(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        label: &str,
        since: Option<OffsetDateTime>,
    ) -> AppResult<Vec<ForgeIssue>> {
        Self::check_kind(conn)?;
        let since_text = since.map(format_time).transpose()?;
        let mut query = vec![("labels", label), ("state", "open"), ("per_page", "100")];
        if let Some(text) = since_text.as_deref() {
            query.push(("since", text));
        }
        let url = join_query(&conn.api_base, &format!("repos/{slug}/issues"), &query)?;
        let mut issues = Vec::new();
        for raw in self.http.get_list::<Issue>(conn, url).await? {
            if let Some(issue) = raw.into_issue()?
                && since.is_none_or(|at| issue.updated_at >= at)
            {
                issues.push(issue);
            }
        }
        Ok(issues)
    }

    async fn close_issue(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        comment: &str,
    ) -> AppResult<()> {
        Self::check_kind(conn)?;
        let base = &conn.api_base;
        let note = Request::new(
            conn,
            Method::POST,
            join(base, &format!("repos/{slug}/issues/{number}/comments"))?,
        )
        .json(json!({ "body": comment }));
        self.http.send(note).await?;
        let close = Request::new(
            conn,
            Method::PATCH,
            join(base, &format!("repos/{slug}/issues/{number}"))?,
        )
        .json(json!({ "state": "closed", "state_reason": "completed" }));
        self.http.send(close).await.map(|_| ())
    }

    async fn create_pr(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        pr: &NewPullRequest,
    ) -> AppResult<ForgePr> {
        Self::check_kind(conn)?;
        let request = Request::new(
            conn,
            Method::POST,
            join(&conn.api_base, &format!("repos/{slug}/pulls"))?,
        )
        .json(json!({ "title": pr.title, "body": pr.body, "head": pr.head, "base": pr.base }));
        let reply = self.http.send(request).await?;
        Ok(parse_json::<Pull>(&reply.body)?.into())
    }

    async fn get_pr(&self, conn: &ForgeAuth, slug: &ForgeSlug, number: u64) -> AppResult<ForgePr> {
        Self::check_kind(conn)?;
        self.get_pull(conn, slug, number).await
    }

    async fn list_threads(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
    ) -> AppResult<Vec<ForgeThread>> {
        Self::check_kind(conn)?;
        self.threads(conn, slug, number).await
    }

    async fn reply_and_resolve(
        &self,
        conn: &ForgeAuth,
        _slug: &ForgeSlug,
        _number: u64,
        thread: &str,
        body: &str,
    ) -> AppResult<()> {
        Self::check_kind(conn)?;
        self.reply_resolve(conn, thread, body).await
    }

    async fn ci_status(&self, conn: &ForgeAuth, slug: &ForgeSlug, sha: &str) -> AppResult<ForgeCi> {
        Self::check_kind(conn)?;
        self.ci(conn, slug, &encode_segment(sha)).await
    }

    async fn ci_log_tail(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        check: &ForgeCheckRef,
        max_bytes: usize,
    ) -> AppResult<Option<String>> {
        Self::check_kind(conn)?;
        self.log_tail(conn, slug, check, max_bytes).await
    }

    async fn merge_pr(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        expected_head: &str,
    ) -> AppResult<MergeResult> {
        Self::check_kind(conn)?;
        let url = join(
            &conn.api_base,
            &format!("repos/{slug}/pulls/{number}/merge"),
        )?;
        let request = Request::new(conn, Method::PUT, url)
            .json(json!({ "merge_method": "merge", "sha": expected_head }))
            .pass(&[405, 409, 422]);
        let reply = self.http.send(request).await?;
        let body: MergeBody = parse_json(&reply.body)?;
        Ok(match (reply.status, body.sha) {
            (200, Some(sha)) => MergeResult::Merged { sha },
            (409, _) => MergeResult::HeadChanged,
            _ => MergeResult::NotMergeable {
                reason: body
                    .message
                    .unwrap_or_else(|| "the forge refused the merge".into()),
            },
        })
    }

    async fn delete_branch(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        branch: &str,
    ) -> AppResult<()> {
        Self::check_kind(conn)?;
        let path: Vec<String> = branch.split('/').map(encode_segment).collect();
        let url = join(
            &conn.api_base,
            &format!("repos/{slug}/git/refs/heads/{}", path.join("/")),
        )?;
        self.http
            .send(Request::new(conn, Method::DELETE, url).pass(&[404, 422]))
            .await
            .map(|_| ())
    }
}
