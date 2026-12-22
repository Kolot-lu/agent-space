//! Loopback mock forge server shared by the client tests.

#![allow(dead_code, unreachable_pub, clippy::unwrap_used, clippy::expect_used)]

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, Response};
use kas_app::ports::ForgeAuth;
use kas_domain::{ForgeKind, SecretValue};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use url::Url;

/// Reads a JSON fixture under `tests/fixtures/`.
macro_rules! fixture {
    ($path:expr) => {
        include_str!(concat!("fixtures/", $path))
    };
}
pub(crate) use fixture;

/// One request the mock received.
#[derive(Clone)]
pub struct Seen {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: HeaderMap,
    pub body: String,
}

impl Seen {
    pub fn token(&self) -> String {
        let bearer = self
            .headers
            .get("authorization")
            .and_then(|v| v.to_str().ok());
        let private = self
            .headers
            .get("private-token")
            .and_then(|v| v.to_str().ok());
        bearer.map_or_else(
            || private.unwrap_or_default().to_owned(),
            |v| v.trim_start_matches("Bearer ").to_owned(),
        )
    }

    pub fn query_has(&self, pair: &str) -> bool {
        self.query.split('&').any(|part| part == pair)
    }
}

/// One canned answer.
pub struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Answer {
    pub fn json(body: &str) -> Self {
        Self::status(200)
            .header("content-type", "application/json")
            .body(body)
    }

    pub fn text(body: &str) -> Self {
        Self::status(200).body(body)
    }

    pub fn status(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: String::new(),
        }
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn body(mut self, body: &str) -> Self {
        body.clone_into(&mut self.body);
        self
    }

    pub fn message(status: u16, message: &str) -> Self {
        Self::status(status)
            .header("content-type", "application/json")
            .body(&format!("{{\"message\":\"{message}\"}}"))
    }
}

type Handler = Arc<dyn Fn(&Seen) -> Answer + Send + Sync>;

/// Running mock server; stops on drop.
pub struct Mock {
    pub base: Url,
    seen: Arc<Mutex<Vec<Seen>>>,
    task: JoinHandle<()>,
}

impl Drop for Mock {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Mock {
    pub async fn start(handler: impl Fn(&Seen) -> Answer + Send + Sync + 'static) -> Self {
        let handler: Handler = Arc::new(handler);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let app = Router::new().fallback(move |request: Request<Body>| {
            let (handler, log) = (handler.clone(), log.clone());
            async move { respond(&handler, &log, request).await }
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let base =
            Url::parse(&format!("http://{}", listener.local_addr().expect("addr"))).expect("url");
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        Self { base, seen, task }
    }

    pub fn requests(&self) -> Vec<Seen> {
        self.seen.lock().expect("log").clone()
    }

    pub fn auth(&self, kind: ForgeKind, token: &str) -> ForgeAuth {
        ForgeAuth {
            kind,
            api_base: self.base.clone(),
            token: SecretValue::new(token).expect("token"),
        }
    }
}

async fn respond(
    handler: &Handler,
    log: &Mutex<Vec<Seen>>,
    request: Request<Body>,
) -> Response<Body> {
    let (parts, body) = request.into_parts();
    let bytes = to_bytes(body, 1 << 20).await.unwrap_or_default();
    let seen = Seen {
        method: parts.method.to_string(),
        path: parts.uri.path().to_owned(),
        query: parts.uri.query().unwrap_or_default().to_owned(),
        headers: parts.headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    };
    if seen.token().is_empty() {
        // Every client under test authenticates. A tokenless request is a stray dial on a
        // recycled loopback port, so it is neither recorded nor handed to the test handler.
        return Response::builder()
            .status(404)
            .body(Body::empty())
            .expect("response");
    }
    log.lock().expect("log").push(seen.clone());
    let answer = handler(&seen);
    let mut response = Response::builder().status(answer.status);
    for (name, value) in &answer.headers {
        response = response.header(name, value);
    }
    response.body(Body::from(answer.body)).expect("response")
}

/// Answers the shared token cases; `None` means the token is valid.
pub fn token_gate(seen: &Seen) -> Option<Answer> {
    match seen.token().as_str() {
        "bad-token" => Some(Answer::message(401, "Bad credentials")),
        "scope-token" => Some(Answer::message(403, "Resource not accessible")),
        "rate-token" => Some(Answer::message(429, "slow down").header("retry-after", "12")),
        _ => None,
    }
}

/// Merges PR 3 with head `abc123` and returns the outcome.
pub async fn merge_outcome(
    client: &dyn kas_app::ports::ForgeClient,
    auth: &ForgeAuth,
) -> kas_app::ports::MergeResult {
    let slug = kas_domain::ForgeSlug::new("acme/widget").unwrap();
    client.merge_pr(auth, &slug, 3, "abc123").await.unwrap()
}
