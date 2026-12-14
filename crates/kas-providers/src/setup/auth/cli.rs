//! Spawns provider login/logout CLIs and extracts a login URL from output.

use super::plan::{LoginArgs, LoginEnv, login_plan, logout_args};
use super::url::extract_https_url;
use kas_app::{AppError, AppResult, CancelFlag, ProviderAuth, SignInStart};
use kas_domain::ProviderId;
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::oneshot;
use tokio::time::{Instant, timeout};

/// Runs provider login/logout via the real CLI argv (never called against live CLIs in tests).
#[derive(Debug)]
pub struct CliProviderAuth {
    url_wait: Duration,
    /// Receiver for the most recent login child's exit code (tests).
    last_exit: Mutex<Option<oneshot::Receiver<Option<i32>>>>,
}

impl Default for CliProviderAuth {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for CliProviderAuth {
    fn clone(&self) -> Self {
        Self {
            url_wait: self.url_wait,
            last_exit: Mutex::new(None),
        }
    }
}

impl CliProviderAuth {
    /// Production waits (15 s for a login URL).
    #[must_use]
    pub fn new() -> Self {
        Self {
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
        let mut child = spawn_login(binary, plan.args, plan.env)?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AppError::Runtime("login stdout missing".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| AppError::Runtime("login stderr missing".into()))?;
        let (url_tx, url_rx) = oneshot::channel();
        tokio::spawn(pump_lines(stdout, stderr, url_tx));
        let login_url = match wait_for_url(url_rx, &cancel, plan.wait).await {
            Ok(url) => url,
            Err(err) => {
                let _ = kill_child(&mut child).await;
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
        let binary = binary.to_path_buf();
        let provider_name = provider.as_str().to_owned();
        let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        tokio::task::spawn_blocking(move || run_logout(&binary, &args, &provider_name))
            .await
            .map_err(|err| AppError::Runtime(format!("logout join failed: {err}")))?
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

fn spawn_login(binary: &Path, args: LoginArgs, env: LoginEnv) -> AppResult<Child> {
    let mut command = Command::new(binary);
    command.args(args);
    command.stdin(Stdio::null());
    command.stdout(Stdio::piped());
    command.stderr(Stdio::piped());
    command.kill_on_drop(true);
    for &(key, value) in env {
        command.env(key, value);
    }
    command
        .spawn()
        .map_err(|source| AppError::Runtime(format!("spawn login: {source}")))
}

/// Reads until both pipes close. Sends the first URL immediately, then keeps draining
/// (discard, never log) so the CLI does not get SIGPIPE / EPIPE.
async fn pump_lines(
    stdout: impl tokio::io::AsyncRead + Unpin + Send + 'static,
    stderr: impl tokio::io::AsyncRead + Unpin + Send + 'static,
    url_tx: oneshot::Sender<Option<String>>,
) {
    let (line_tx, mut line_rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(forward_lines(stdout, line_tx.clone()));
    tokio::spawn(forward_lines(stderr, line_tx));
    let mut url_tx = Some(url_tx);
    let mut found = None;
    while let Some(line) = line_rx.recv().await {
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

async fn forward_lines(
    reader: impl tokio::io::AsyncRead + Unpin,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(text)) = lines.next_line().await {
        if tx.send(text).is_err() {
            break;
        }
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
    mut child: Child,
    cancel: CancelFlag,
    exit_tx: oneshot::Sender<Option<i32>>,
) {
    loop {
        if cancel.is_cancelled() {
            let _ = kill_child(&mut child).await;
            let _ = exit_tx.send(None);
            return;
        }
        match timeout(Duration::from_millis(100), child.wait()).await {
            Ok(Ok(status)) => {
                let _ = exit_tx.send(status.code());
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

async fn kill_child(child: &mut Child) -> AppResult<()> {
    // Same boundary as ACP/headless: kill_on_drop + Child::kill, no process-group shell-out.
    let _ = child.kill().await;
    let _ = timeout(Duration::from_secs(2), child.wait()).await;
    Ok(())
}

fn run_logout(binary: &Path, args: &[String], provider_name: &str) -> AppResult<()> {
    let output = std::process::Command::new(binary)
        .args(args)
        .output()
        .map_err(|source| AppError::Runtime(format!("spawn logout: {source}")))?;
    if output.status.success() {
        return Ok(());
    }
    Err(AppError::Provider(format!(
        "`{provider_name}` logout failed"
    )))
}
