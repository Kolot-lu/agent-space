//! Shared HTTP layer: host checks, auth headers, `ETag` cache and error mapping.

use crate::errors::{header_text, map_error, scrub};
use crate::text::parse_json;
use kas_app::ports::ForgeAuth;
use kas_app::{AppError, AppResult};
use kas_domain::ForgeKind;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Method, redirect};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;
use std::time::Duration;
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_PAGES: usize = 10;
const MAX_CACHE_ENTRIES: usize = 256;

/// One response; `body` is the cached body after a 304.
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) headers: HeaderMap,
    pub(crate) body: String,
}

/// One outgoing request. `pass` lists error statuses the caller handles itself.
pub(crate) struct Request<'a> {
    pub(crate) auth: &'a ForgeAuth,
    pub(crate) method: Method,
    pub(crate) url: Url,
    pub(crate) body: Option<serde_json::Value>,
    pub(crate) pass: &'static [u16],
}

impl<'a> Request<'a> {
    pub(crate) fn new(auth: &'a ForgeAuth, method: Method, url: Url) -> Self {
        Self {
            auth,
            method,
            url,
            body: None,
            pass: &[],
        }
    }

    pub(crate) fn get(auth: &'a ForgeAuth, url: Url) -> Self {
        Self::new(auth, Method::GET, url)
    }

    pub(crate) fn json(mut self, body: serde_json::Value) -> Self {
        self.body = Some(body);
        self
    }

    pub(crate) fn pass(mut self, statuses: &'static [u16]) -> Self {
        self.pass = statuses;
        self
    }
}

struct Cached {
    etag: String,
    headers: HeaderMap,
    body: String,
}

/// HTTP client shared by the GitHub and GitLab implementations.
pub(crate) struct Http {
    client: reqwest::Client,
    cache: Mutex<HashMap<String, Cached>>,
    plain_loopback: bool,
}

impl Http {
    pub(crate) fn new(plain_loopback: bool) -> AppResult<Self> {
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(redirect::Policy::none())
            .user_agent("kas-forge")
            .build()
            .map_err(|_| AppError::Runtime("cannot build the forge HTTP client".into()))?;
        Ok(Self {
            client,
            cache: Mutex::new(HashMap::new()),
            plain_loopback,
        })
    }

    /// Sends `request` and maps failures to [`AppError`].
    pub(crate) async fn send(&self, request: Request<'_>) -> AppResult<Reply> {
        let token = request.auth.token.expose();
        self.check_url(request.auth, &request.url)?;
        let cache_key = (request.method == Method::GET).then(|| cache_key(&request));
        let mut builder = self
            .client
            .request(request.method.clone(), request.url.clone())
            .headers(auth_headers(request.auth)?);
        if let Some(etag) = cache_key.as_deref().and_then(|key| self.cached_etag(key)) {
            builder = builder.header("If-None-Match", etag);
        }
        if let Some(body) = &request.body {
            builder = builder.json(body);
        }
        let response = builder.send().await.map_err(|err| {
            AppError::Provider(scrub(
                &format!("forge request failed: {}", err.without_url()),
                token,
            ))
        })?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = response.text().await.map_err(|err| {
            AppError::Provider(scrub(
                &format!("forge response failed: {}", err.without_url()),
                token,
            ))
        })?;
        if status == 304 {
            return self.cached_reply(cache_key.as_deref());
        }
        if (200..300).contains(&status) {
            self.remember(cache_key, &headers, &body);
            return Ok(Reply {
                status,
                headers,
                body,
            });
        }
        if request.pass.contains(&status) {
            return Ok(Reply {
                status,
                headers,
                body,
            });
        }
        Err(map_error(status, &headers, &body, token))
    }

    /// GET a body, or `None` when the forge answers 404.
    pub(crate) async fn get_optional(
        &self,
        auth: &ForgeAuth,
        url: Url,
    ) -> AppResult<Option<String>> {
        let reply = self.send(Request::get(auth, url).pass(&[404])).await?;
        Ok((reply.status != 404).then_some(reply.body))
    }

    /// GET a JSON list, following `Link: rel="next"` on the same host.
    pub(crate) async fn get_list<T: DeserializeOwned>(
        &self,
        auth: &ForgeAuth,
        first: Url,
    ) -> AppResult<Vec<T>> {
        let mut items = Vec::new();
        let mut next = Some(first);
        for _ in 0..MAX_PAGES {
            let Some(url) = next.take() else { break };
            let reply = self.send(Request::get(auth, url.clone())).await?;
            items.extend(parse_json::<Vec<T>>(&reply.body)?);
            next = next_link(&reply.headers, &url);
        }
        Ok(items)
    }

    fn check_url(&self, auth: &ForgeAuth, url: &Url) -> AppResult<()> {
        let base = &auth.api_base;
        let loopback = matches!(base.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
        let scheme_ok = base.scheme() == "https"
            || (self.plain_loopback && loopback && base.scheme() == "http");
        if !scheme_ok {
            return Err(AppError::Validation("forge API base must use https".into()));
        }
        if url.scheme() != base.scheme()
            || url.host_str() != base.host_str()
            || url.port() != base.port()
        {
            return Err(AppError::Validation(
                "request leaves the configured forge host; refused".into(),
            ));
        }
        Ok(())
    }

    fn cached_etag(&self, key: &str) -> Option<String> {
        let cache = self.cache.lock().ok()?;
        cache.get(key).map(|entry| entry.etag.clone())
    }

    fn cached_reply(&self, key: Option<&str>) -> AppResult<Reply> {
        let cached = key.and_then(|key| {
            let cache = self.cache.lock().ok()?;
            cache
                .get(key)
                .map(|entry| (entry.headers.clone(), entry.body.clone()))
        });
        let (headers, body) = cached
            .ok_or_else(|| AppError::Provider("forge answered 304 without a cached copy".into()))?;
        Ok(Reply {
            status: 200,
            headers,
            body,
        })
    }

    fn remember(&self, key: Option<String>, headers: &HeaderMap, body: &str) {
        let (Some(key), Some(etag)) = (key, header_text(headers, "etag")) else {
            return;
        };
        if let Ok(mut cache) = self.cache.lock() {
            if cache.len() >= MAX_CACHE_ENTRIES {
                cache.clear();
            }
            cache.insert(
                key,
                Cached {
                    etag,
                    headers: headers.clone(),
                    body: body.to_owned(),
                },
            );
        }
    }
}

fn cache_key(request: &Request<'_>) -> String {
    let mut hasher = DefaultHasher::new();
    request.auth.token.expose().hash(&mut hasher);
    format!("{:x}|{}", hasher.finish(), request.url)
}

fn auth_headers(auth: &ForgeAuth) -> AppResult<HeaderMap> {
    let mut headers = HeaderMap::new();
    let invalid = || AppError::Validation("token contains characters a header cannot carry".into());
    let (name, value) = match auth.kind {
        ForgeKind::GitHub => {
            headers.insert(
                "Accept",
                HeaderValue::from_static("application/vnd.github+json"),
            );
            ("authorization", format!("Bearer {}", auth.token.expose()))
        }
        ForgeKind::GitLab => ("private-token", auth.token.expose().to_owned()),
    };
    let mut value = HeaderValue::from_str(&value).map_err(|_| invalid())?;
    value.set_sensitive(true);
    headers.insert(HeaderName::from_static(name), value);
    Ok(headers)
}

/// URL of `rel="next"` when it stays on the same host.
fn next_link(headers: &HeaderMap, current: &Url) -> Option<Url> {
    let link = header_text(headers, "link")?;
    let part = link.split(',').find(|part| part.contains("rel=\"next\""))?;
    let target = part
        .split(';')
        .next()?
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>');
    let url = Url::parse(target).ok()?;
    (url.host_str() == current.host_str() && url.scheme() == current.scheme()).then_some(url)
}

/// Joins `path` onto `base`, keeping the base's own path prefix.
pub(crate) fn join(base: &Url, path: &str) -> AppResult<Url> {
    let text = format!(
        "{}/{}",
        base.as_str().trim_end_matches('/'),
        path.trim_start_matches('/')
    );
    Url::parse(&text).map_err(|_| AppError::Validation("invalid forge URL".into()))
}

/// Joins `path` and appends query pairs.
pub(crate) fn join_query(base: &Url, path: &str, query: &[(&str, &str)]) -> AppResult<Url> {
    let mut url = join(base, path)?;
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    Ok(url)
}
