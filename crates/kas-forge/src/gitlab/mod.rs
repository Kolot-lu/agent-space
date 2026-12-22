//! GitLab REST v4 client.

mod ci;
mod types;

use crate::http::{self, Http, Request};
use crate::text::{encode_segment, format_time, parse_json};
use kas_app::ports;
use kas_app::ports::ForgeClient;
use kas_app::{AppError, AppResult};
use kas_domain::{ForgeKind, ForgeSlug};
use reqwest::Method;
use serde_json::json;
use time::OffsetDateTime;
use types::{Discussion, Issue, MergeRequest, TokenInfo, User};
use url::Url;

/// GitLab.com and self-hosted GitLab client.
pub struct GitLabClient {
    http: Http,
}

client_constructors!(GitLabClient);

impl GitLabClient {
    /// API root: the user's base, with `/api/v4` added when missing.
    fn api(auth: &ports::ForgeAuth) -> AppResult<Url> {
        if auth.kind != ForgeKind::GitLab {
            return Err(AppError::Validation(
                "connection is not a GitLab connection".into(),
            ));
        }
        let text = auth.api_base.as_str().trim_end_matches('/');
        if text.ends_with("/api/v4") {
            Ok(auth.api_base.clone())
        } else {
            http::join(&auth.api_base, "api/v4")
        }
    }

    /// Project path in the URL-encoded form the API wants.
    fn project(slug: &ForgeSlug) -> String {
        slug.as_str().replace('/', "%2F")
    }

    /// Browser URL of a merge request, derived from the API base.
    fn web_url(auth: &ports::ForgeAuth, slug: &ForgeSlug, number: u64) -> AppResult<String> {
        let api = Self::api(auth)?;
        let root = api
            .as_str()
            .trim_end_matches('/')
            .trim_end_matches("/api/v4")
            .to_owned();
        Ok(format!("{root}/{slug}/-/merge_requests/{number}"))
    }

    async fn get_mr(
        &self,
        auth: &ports::ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
    ) -> AppResult<MergeRequest> {
        let url = http::join(
            &Self::api(auth)?,
            &format!("projects/{}/merge_requests/{number}", Self::project(slug)),
        )?;
        parse_json(&self.http.send(Request::get(auth, url)).await?.body)
    }
}

#[async_trait::async_trait]
impl ForgeClient for GitLabClient {
    async fn verify(&self, conn: &ports::ForgeAuth) -> AppResult<ports::ForgeAccount> {
        let api = Self::api(conn)?;
        let user: User = parse_json(
            &self
                .http
                .send(Request::get(conn, http::join(&api, "user")?))
                .await?
                .body,
        )?;
        let info = self
            .http
            .send(Request::get(conn, http::join(&api, "personal_access_tokens/self")?).pass(&[404]))
            .await?;
        let scopes = if info.status == 200 {
            parse_json::<TokenInfo>(&info.body)?.scopes
        } else {
            Vec::new()
        };
        Ok(ports::ForgeAccount {
            login: user.username,
            scopes,
        })
    }

    async fn list_issues(
        &self,
        conn: &ports::ForgeAuth,
        slug: &ForgeSlug,
        label: &str,
        since: Option<OffsetDateTime>,
    ) -> AppResult<Vec<ports::ForgeIssue>> {
        let since_text = since.map(format_time).transpose()?;
        let mut query = vec![("labels", label), ("state", "opened"), ("per_page", "100")];
        if let Some(text) = since_text.as_deref() {
            query.push(("updated_after", text));
        }
        let url = http::join_query(
            &Self::api(conn)?,
            &format!("projects/{}/issues", Self::project(slug)),
            &query,
        )?;
        let mut issues = Vec::new();
        for raw in self.http.get_list::<Issue>(conn, url).await? {
            let issue = raw.into_issue()?;
            if since.is_none_or(|at| issue.updated_at >= at) {
                issues.push(issue);
            }
        }
        Ok(issues)
    }

    async fn close_issue(
        &self,
        conn: &ports::ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        comment: &str,
    ) -> AppResult<()> {
        let base = format!("projects/{}/issues/{number}", Self::project(slug));
        let api = Self::api(conn)?;
        let note = Request::new(
            conn,
            Method::POST,
            http::join(&api, &format!("{base}/notes"))?,
        )
        .json(json!({ "body": comment }));
        self.http.send(note).await?;
        let close = Request::new(conn, Method::PUT, http::join(&api, &base)?)
            .json(json!({ "state_event": "close" }));
        self.http.send(close).await.map(|_| ())
    }

    async fn create_pr(
        &self,
        conn: &ports::ForgeAuth,
        slug: &ForgeSlug,
        pr: &ports::NewPullRequest,
    ) -> AppResult<ports::ForgePr> {
        let url = http::join(
            &Self::api(conn)?,
            &format!("projects/{}/merge_requests", Self::project(slug)),
        )?;
        let request = Request::new(conn, Method::POST, url).json(json!({
            "title": pr.title,
            "description": pr.body,
            "source_branch": pr.head,
            "target_branch": pr.base,
        }));
        Ok(parse_json::<MergeRequest>(&self.http.send(request).await?.body)?.into())
    }

    async fn get_pr(
        &self,
        conn: &ports::ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
    ) -> AppResult<ports::ForgePr> {
        Ok(self.get_mr(conn, slug, number).await?.into())
    }

    async fn list_threads(
        &self,
        conn: &ports::ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
    ) -> AppResult<Vec<ports::ForgeThread>> {
        let path = format!(
            "projects/{}/merge_requests/{number}/discussions",
            Self::project(slug)
        );
        let url = http::join_query(&Self::api(conn)?, &path, &[("per_page", "100")])?;
        let web = Self::web_url(conn, slug, number)?;
        let discussions: Vec<Discussion> = self.http.get_list(conn, url).await?;
        Ok(discussions
            .into_iter()
            .filter_map(|item| item.into_thread(&web))
            .collect())
    }

    async fn reply_and_resolve(
        &self,
        conn: &ports::ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        thread: &str,
        body: &str,
    ) -> AppResult<()> {
        let path = format!(
            "projects/{}/merge_requests/{number}/discussions/{}",
            Self::project(slug),
            encode_segment(thread)
        );
        let api = Self::api(conn)?;
        let note = Request::new(
            conn,
            Method::POST,
            http::join(&api, &format!("{path}/notes"))?,
        )
        .json(json!({ "body": body }));
        self.http.send(note).await?;
        let resolve = Request::new(conn, Method::PUT, http::join(&api, &path)?)
            .json(json!({ "resolved": true }));
        self.http.send(resolve).await.map(|_| ())
    }

    async fn ci_status(
        &self,
        conn: &ports::ForgeAuth,
        slug: &ForgeSlug,
        sha: &str,
    ) -> AppResult<ports::ForgeCi> {
        self.ci(conn, &Self::project(slug), sha).await
    }

    async fn ci_log_tail(
        &self,
        conn: &ports::ForgeAuth,
        slug: &ForgeSlug,
        check: &ports::ForgeCheckRef,
        max_bytes: usize,
    ) -> AppResult<Option<String>> {
        self.trace_tail(conn, &Self::project(slug), check, max_bytes)
            .await
    }

    async fn merge_pr(
        &self,
        conn: &ports::ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        expected_head: &str,
    ) -> AppResult<ports::MergeResult> {
        let path = format!(
            "projects/{}/merge_requests/{number}/merge",
            Self::project(slug)
        );
        let request = Request::new(conn, Method::PUT, http::join(&Self::api(conn)?, &path)?)
            .json(json!({ "sha": expected_head, "should_remove_source_branch": false }))
            .pass(&[405, 406, 409, 422]);
        let reply = self.http.send(request).await?;
        match reply.status {
            200 => {
                let sha = parse_json::<MergeRequest>(&reply.body)?
                    .merge_sha()
                    .unwrap_or_default();
                Ok(ports::MergeResult::Merged { sha })
            }
            409 => Ok(ports::MergeResult::HeadChanged),
            _ => {
                let reason = serde_json::from_str::<serde_json::Value>(&reply.body)
                    .ok()
                    .and_then(|json| {
                        json.get("message")
                            .and_then(|text| text.as_str().map(str::to_owned))
                    })
                    .unwrap_or_else(|| "the forge refused the merge".into());
                Ok(ports::MergeResult::NotMergeable { reason })
            }
        }
    }

    async fn delete_branch(
        &self,
        conn: &ports::ForgeAuth,
        slug: &ForgeSlug,
        branch: &str,
    ) -> AppResult<()> {
        let path = format!(
            "projects/{}/repository/branches/{}",
            Self::project(slug),
            encode_segment(branch)
        );
        let url = http::join(&Self::api(conn)?, &path)?;
        self.http
            .send(Request::new(conn, Method::DELETE, url).pass(&[404]))
            .await
            .map(|_| ())
    }
}
