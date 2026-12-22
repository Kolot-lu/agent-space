//! Review threads through GitHub's GraphQL API.

use super::GitHubClient;
use crate::http::{Request, join};
use crate::text::parse_json;
use kas_app::ports::{ForgeAuth, ForgeThread};
use kas_app::{AppError, AppResult};
use kas_domain::ForgeSlug;
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

const THREADS_QUERY: &str = "query($owner: String!, $name: String!, $number: Int!) { \
repository(owner: $owner, name: $name) { pullRequest(number: $number) { \
reviewThreads(first: 100) { nodes { id isResolved path line \
comments(first: 1) { nodes { body url author { login } } } } } } } }";

const REPLY_MUTATION: &str = "mutation($thread: ID!, $body: String!) { \
addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) { \
comment { id } } \
resolveReviewThread(input: {threadId: $thread}) { thread { id } } }";

#[derive(Deserialize)]
struct Envelope {
    data: Option<Value>,
    #[serde(default)]
    errors: Vec<GqlError>,
}

#[derive(Deserialize)]
struct GqlError {
    message: String,
}

#[derive(Deserialize)]
struct Thread {
    id: String,
    #[serde(rename = "isResolved")]
    is_resolved: bool,
    path: Option<String>,
    line: Option<u64>,
    comments: Comments,
}

#[derive(Deserialize)]
struct Comments {
    nodes: Vec<Comment>,
}

#[derive(Deserialize)]
struct Comment {
    body: String,
    url: String,
    author: Option<Author>,
}

#[derive(Deserialize)]
struct Author {
    login: String,
}

/// `https://host/api/v3` → `https://host/api/graphql`; `https://api.github.com` → `/graphql`.
fn endpoint(base: &Url) -> AppResult<Url> {
    let text = base.as_str().trim_end_matches('/');
    match text.strip_suffix("/v3") {
        Some(root) => Url::parse(&format!("{root}/graphql"))
            .map_err(|_| AppError::Validation("invalid forge URL".into())),
        None => join(base, "graphql"),
    }
}

impl GitHubClient {
    async fn graphql(&self, auth: &ForgeAuth, query: &str, variables: Value) -> AppResult<Value> {
        let url = endpoint(&auth.api_base)?;
        let request = Request::new(auth, Method::POST, url)
            .json(json!({ "query": query, "variables": variables }));
        let reply = self.http.send(request).await?;
        let envelope: Envelope = parse_json(&reply.body)?;
        if let Some(error) = envelope.errors.first() {
            return Err(AppError::Validation(crate::errors::scrub(
                &format!("forge rejected the query: {}", error.message),
                auth.token.expose(),
            )));
        }
        envelope
            .data
            .ok_or_else(|| AppError::Provider("forge returned no data".into()))
    }

    pub(super) async fn threads(
        &self,
        auth: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
    ) -> AppResult<Vec<ForgeThread>> {
        let variables = json!({ "owner": slug.owner(), "name": slug.name(), "number": number });
        let data = self.graphql(auth, THREADS_QUERY, variables).await?;
        let nodes = data
            .pointer("/repository/pullRequest/reviewThreads/nodes")
            .cloned()
            .ok_or_else(|| AppError::Validation("pull request not found".into()))?;
        let threads: Vec<Thread> = serde_json::from_value(nodes)
            .map_err(|_| AppError::Provider("forge returned an unexpected response".into()))?;
        Ok(threads.into_iter().filter_map(into_thread).collect())
    }

    pub(super) async fn reply_resolve(
        &self,
        auth: &ForgeAuth,
        thread: &str,
        body: &str,
    ) -> AppResult<()> {
        self.graphql(
            auth,
            REPLY_MUTATION,
            json!({ "thread": thread, "body": body }),
        )
        .await
        .map(|_| ())
    }
}

fn into_thread(thread: Thread) -> Option<ForgeThread> {
    let first = thread.comments.nodes.into_iter().next()?;
    Some(ForgeThread {
        id: thread.id,
        resolved: thread.is_resolved,
        path: thread.path,
        line: thread.line,
        body: first.body,
        author: first.author.map_or_else(String::new, |author| author.login),
        url: first.url,
    })
}
