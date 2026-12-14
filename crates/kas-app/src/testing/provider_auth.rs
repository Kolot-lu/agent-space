//! Fakes for [`ProviderAuth`](crate::ports::ProviderAuth) and [`UrlOpener`](crate::ports::UrlOpener).

use crate::ports::{CancelFlag, ProviderAuth, SignInStart, UrlOpener};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// Scripted provider auth for service tests.
#[derive(Default)]
pub struct FakeProviderAuth {
    inner: Mutex<FakeAuthState>,
}

#[derive(Default)]
struct FakeAuthState {
    start: FakeSignInScript,
    sign_out_everywhere_calls: Vec<(String, PathBuf)>,
    allowed_hosts: Vec<String>,
    allow_all_https: bool,
}

/// What [`FakeProviderAuth::start_sign_in`] returns.
#[derive(Debug, Clone)]
pub enum FakeSignInScript {
    /// Returns a login URL immediately.
    Url(String),
    /// Returns success with no URL (CLI opened the browser).
    OpenedBrowser,
    /// Returns a provider error.
    Error(String),
    /// Waits until cancelled, then returns a validation error.
    HangUntilCancel,
}

impl Default for FakeSignInScript {
    fn default() -> Self {
        Self::Url("https://cursor.com/loginDeepControl?challenge=PLACEHOLDER".into())
    }
}

impl FakeProviderAuth {
    /// Default: returns a cursor-shaped placeholder URL; allows `*.cursor.com` / `claude.ai`.
    #[must_use]
    pub fn new() -> Self {
        let auth = Self::default();
        {
            let mut inner = lock(&auth.inner);
            inner.allow_all_https = false;
            inner.allowed_hosts = vec![
                "cursor.com".into(),
                "authenticator.cursor.com".into(),
                "claude.ai".into(),
                "console.anthropic.com".into(),
                "api.anthropic.com".into(),
            ];
        }
        auth
    }

    /// Sets the next `start_sign_in` behaviour.
    pub fn set_start(&self, script: FakeSignInScript) {
        lock(&self.inner).start = script;
    }

    /// Records of `sign_out_everywhere` calls.
    #[must_use]
    pub fn sign_out_everywhere_calls(&self) -> Vec<(String, PathBuf)> {
        lock(&self.inner).sign_out_everywhere_calls.clone()
    }
}

#[async_trait::async_trait]
impl ProviderAuth for FakeProviderAuth {
    async fn start_sign_in(
        &self,
        _provider: &ProviderId,
        _binary: &Path,
        cancel: CancelFlag,
    ) -> AppResult<SignInStart> {
        let script = lock(&self.inner).start.clone();
        match script {
            FakeSignInScript::Url(url) => Ok(SignInStart {
                login_url: Some(url),
            }),
            FakeSignInScript::OpenedBrowser => Ok(SignInStart { login_url: None }),
            FakeSignInScript::Error(message) => Err(AppError::Provider(message)),
            FakeSignInScript::HangUntilCancel => {
                while !cancel.is_cancelled() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                Err(AppError::Validation("sign-in cancelled".into()))
            }
        }
    }

    async fn sign_out_everywhere(&self, provider: &ProviderId, binary: &Path) -> AppResult<()> {
        lock(&self.inner)
            .sign_out_everywhere_calls
            .push((provider.as_str().to_owned(), binary.to_path_buf()));
        Ok(())
    }

    fn allows_sign_in_url(&self, _provider: &ProviderId, url: &str) -> bool {
        let inner = lock(&self.inner);
        if !url.starts_with("https://") {
            return false;
        }
        if inner.allow_all_https {
            return true;
        }
        let Some(host) = https_host(url) else {
            return false;
        };
        inner
            .allowed_hosts
            .iter()
            .any(|allowed| host == *allowed || host_is_subdomain(&host, allowed))
    }
}

/// Records URLs passed to [`UrlOpener::open`].
#[derive(Default)]
pub struct RecordingUrlOpener {
    opened: Mutex<Vec<String>>,
}

impl RecordingUrlOpener {
    /// Empty recording opener.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// URLs that were opened, in order.
    #[must_use]
    pub fn opened(&self) -> Vec<String> {
        lock(&self.opened).clone()
    }
}

impl UrlOpener for RecordingUrlOpener {
    fn open(&self, url: &str) -> AppResult<()> {
        lock(&self.opened).push(url.to_owned());
        Ok(())
    }
}

fn https_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let host_port = rest.split(['/', '?', '#']).next()?;
    let host = host_port
        .rsplit_once('@')
        .map_or(host_port, |(_, after)| after);
    let host = match host.rsplit_once(':') {
        Some((name, port)) if port.chars().all(|ch| ch.is_ascii_digit()) => name,
        _ => host,
    };
    Some(host.to_ascii_lowercase())
}

fn host_is_subdomain(host: &str, apex: &str) -> bool {
    host.len() > apex.len() + 1
        && host.ends_with(apex)
        && host.as_bytes().get(host.len() - apex.len() - 1) == Some(&b'.')
}
