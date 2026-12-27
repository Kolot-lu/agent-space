//! Spawns provider login/logout CLIs and extracts a login URL from output.

use super::plan::{LoginArgs, LoginEnv, login_plan, logout_args};
use super::url::extract_https_url;
use crate::cli::{Caller, log_start};
use crate::process::LOGOUT_TIMEOUT;
use kas_app::{
    AppError, AppResult, CancelFlag, PipedProcess, ProcessSpawner, ProcessSpec, ProviderAuth,
    SignInStart,
};
use kas_domain::ProviderId;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::time::{Instant, timeout};

/// Runs provider login/logout via the real CLI argv (never called against live CLIs in tests).
pub struct CliProviderAuth {
    spawner: Arc<dyn ProcessSpawner>,
    url_wait: Duration,
    /// Receiver for the most recent login child's exit code (tests).
    last_exit: Mutex<Option<oneshot::Receiver<Option<i32>>>>,
}

impl std::fmt::Debug for CliProviderAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CliProviderAuth")
            .field("url_wait", &self.url_wait)
            .finish_non_exhaustive()
    }
}

impl Clone for CliProviderAuth {
    fn clone(&self) -> Self {
        Self {
            spawner: Arc::clone(&self.spawner),
            url_wait: self.url_wait,
            last_exit: Mutex::new(None),
        }
    }
}

impl CliProviderAuth {
    /// Production waits (15 s for a login URL); processes start through `spawner`.
    #[must_use]
    pub fn new(spawner: Arc<dyn ProcessSpawner>) -> Self {
        Self {
            spawner,
            url_wait: Duration::from_secs(15),
            last_exit: Mutex::new(None),
        }
    }

    /// Overrides the URL wait (tests).
    #[must_use]
    pub fn with_url_wait(mut self, url_wait: Duration) -> Self {
        self.url_wait = url_wait;
        self
    }

    /// Waits for the login child started by the latest [`Self::start_sign_in`] to exit.
    ///
    /// Returns the exit code (`None` if the process was killed by a signal).
    ///
    /// # Errors
    /// Returns when no login is tracked or the waiter was already taken.
    pub async fn wait_login_exit(&self) -> AppResult<Option<i32>> {
        let receiver = self
            .last_exit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
            .ok_or_else(|| AppError::Runtime("no login exit waiter".into()))?;
        receiver
            .await
            .map_err(|_| AppError::Runtime("login exit waiter dropped".into()))
    }
}

#[async_trait::async_trait]
impl ProviderAuth for CliProviderAuth {
    async fn start_sign_in(
        &self,
        provider: &ProviderId,
        binary: &Path,
        cancel: CancelFlag,
    ) -> AppResult<SignInStart> {
        let plan = login_plan(provider, binary, self.url_wait)?;
        log_start(provider, Caller::SignIn, binary, plan.args);
        let child = self
            .spawner
            .spawn(login_spec(binary, plan.args, plan.env))
            .await
            .map_err(|err| AppError::Runtime(format!("spawn login: {err}")))?;
        let (url_tx, url_rx) = oneshot::channel();
        tokio::spawn(pump_lines(Arc::clone(&child), url_tx));
        let login_url = match wait_for_url(url_rx, &cancel, plan.wait).await {
            Ok(url) => url,
            Err(err) => {
                let _ = child.kill_tree().await;
                let _ = child.wait().await;
                return Err(map_url_wait_error(err, plan.no_url.as_deref()));
            }
        };
        let (exit_tx, exit_rx) = oneshot::channel();
        {
            *self
                .last_exit
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(exit_rx);
        }
        tokio::spawn(supervise_login(child, cancel, exit_tx));
        Ok(SignInStart { login_url })
    }

    async fn sign_out_everywhere(&self, provider: &ProviderId, binary: &Path) -> AppResult<()> {
        let args = logout_args(provider)?;
        log_start(provider, Caller::SignOut, binary, args);
        let spec = ProcessSpec::new(binary, std::env::temp_dir()).args(args.iter().copied());
        let output = self
            .spawner
            .output(spec, LOGOUT_TIMEOUT)
            .await
            .map_err(|err| AppError::Runtime(format!("spawn logout: {err}")))?;
        if output.success() {
            return Ok(());
        }
        Err(AppError::Provider(format!(
            "`{}` logout failed",
            provider.as_str()
        )))
    }

    fn allows_sign_in_url(&self, provider: &ProviderId, url: &str) -> bool {
        super::allows_sign_in_url(provider, url)
    }
}

#[derive(Clone, Copy)]
enum UrlWaitError {
    Timeout,
    Cancelled,
    Closed,
}

fn login_spec(binary: &Path, args: LoginArgs, env: LoginEnv) -> ProcessSpec {
    ProcessSpec::new(binary, std::env::temp_dir())
        .args(args.iter().copied())
        .env(env.iter().copied())
        .merged_output()
}

/// Reads until the stream ends. Sends the first URL immediately, then keeps draining
/// (discard, never log) so the CLI does not block on a full pipe.
async fn pump_lines(child: Arc<dyn PipedProcess>, url_tx: oneshot::Sender<Option<String>>) {
    let mut url_tx = Some(url_tx);
    let mut found = None;
    while let Some(line) = child.next_line().await {
        if found.is_none()
            && let Some(url) = extract_https_url(&line)
        {
            found = Some(url.clone());
            if let Some(tx) = url_tx.take() {
                let _ = tx.send(Some(url));
            }
        }
    }
    if let Some(tx) = url_tx.take() {
        let _ = tx.send(found);
    }
}

async fn wait_for_url(
    url_rx: oneshot::Receiver<Option<String>>,
    cancel: &CancelFlag,
    wait: Duration,
) -> Result<Option<String>, UrlWaitError> {
    let deadline = Instant::now() + wait;
    tokio::pin!(url_rx);
    loop {
        if cancel.is_cancelled() {
            return Err(UrlWaitError::Cancelled);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(UrlWaitError::Timeout);
        }
        match timeout(Duration::from_millis(50).min(remaining), &mut url_rx).await {
            Ok(Ok(Some(url))) => return Ok(Some(url)),
            Ok(Ok(None) | Err(_)) => return Err(UrlWaitError::Closed),
            Err(_) => {}
        }
    }
}

fn map_url_wait_error(err: UrlWaitError, no_url: Option<&str>) -> AppError {
    match err {
        UrlWaitError::Cancelled => AppError::Validation("sign-in cancelled".into()),
        UrlWaitError::Timeout | UrlWaitError::Closed => match no_url {
            Some(message) => AppError::Provider(message.to_owned()),
            None => AppError::Provider("sign-in did not produce a login URL".into()),
        },
    }
}

async fn supervise_login(
    child: Arc<dyn PipedProcess>,
    cancel: CancelFlag,
    exit_tx: oneshot::Sender<Option<i32>>,
) {
    loop {
        if cancel.is_cancelled() {
            let _ = child.kill_tree().await;
            let _ = child.wait().await;
            let _ = exit_tx.send(None);
            return;
        }
        match timeout(Duration::from_millis(100), child.wait()).await {
            Ok(Ok(code)) => {
                let _ = exit_tx.send(Some(code));
                return;
            }
            Ok(Err(_)) => {
                let _ = exit_tx.send(None);
                return;
            }
            Err(_) => {}
        }
    }
}
