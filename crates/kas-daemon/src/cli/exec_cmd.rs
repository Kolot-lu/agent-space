//! `kas exec`: resolve agent secrets and run a program with masked output.

use clap::Args;
use kas_domain::{Redactor, SecretName, SecretValue};
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::json;
use std::borrow::Cow;
use std::io::{self, Write};
use std::process::{ExitCode, ExitStatus, Stdio};
use tokio::io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::process::Command;

const COMMAND_MAX: usize = 300;
const EXIT_USAGE: u8 = 2;
const EXIT_PENDING: u8 = 3;

/// Arguments for [`run_exec`].
#[derive(Debug, Clone, Args)]
pub struct ExecArgs {
    /// Secret names, comma-separated.
    #[arg(long, value_delimiter = ',', required = true)]
    pub secrets: Vec<String>,
    /// Environment label. Defaults to the daemon default.
    #[arg(long)]
    pub env: Option<String>,
    /// Repository id used for lookup.
    #[arg(long)]
    pub repo: Option<String>,
    /// Program and arguments after `--`.
    #[arg(last = true, required = true)]
    pub command: Vec<String>,
}

/// Runs `kas exec` using process environment and stdio.
pub async fn run_exec(args: ExecArgs) -> ExitCode {
    let mcp = std::env::var("KAS_MCP_URL").ok();
    let token = std::env::var("KAS_AGENT_TOKEN").ok();
    let mut stdout = tokio::io::stdout();
    let mut stderr = tokio::io::stderr();
    ExitCode::from(
        run_exec_io(
            args,
            mcp.as_deref(),
            token.as_deref(),
            &mut stdout,
            &mut stderr,
        )
        .await,
    )
}

/// Runs `kas exec` with explicit MCP credentials and output writers.
pub async fn run_exec_io<Out, Err>(
    args: ExecArgs,
    mcp_url: Option<&str>,
    token: Option<&str>,
    stdout: &mut Out,
    stderr: &mut Err,
) -> u8
where
    Out: AsyncWrite + Unpin,
    Err: AsyncWrite + Unpin,
{
    let Some(mcp_url) = mcp_url.filter(|value| !value.is_empty()) else {
        return fail(stderr, "kas exec: KAS_MCP_URL is not set", EXIT_USAGE).await;
    };
    let Some(token) = token.filter(|value| !value.is_empty()) else {
        return fail(stderr, "kas exec: KAS_AGENT_TOKEN is not set", EXIT_USAGE).await;
    };
    match post_resolve(mcp_url, token, &args).await {
        Ok(ResolveReply::Ready(values)) => run_child(&args.command, values, stdout, stderr).await,
        Ok(ResolveReply::Pending(message)) => fail(stderr, &message, EXIT_PENDING).await,
        Err(message) => fail(stderr, &message, EXIT_USAGE).await,
    }
}

enum ResolveReply {
    Ready(Vec<(SecretName, SecretValue)>),
    Pending(String),
}

#[derive(Deserialize)]
struct ReadyBody {
    values: std::collections::BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct PendingBody {
    message: String,
}

#[derive(Deserialize)]
struct ErrorBody {
    error: String,
}

async fn post_resolve(mcp_url: &str, token: &str, args: &ExecArgs) -> Result<ResolveReply, String> {
    let url = format!("{}/agent/secrets/resolve", mcp_url.trim_end_matches('/'));
    let body = json!({
        "names": args.secrets,
        "env": args.env,
        "repo": args.repo,
        "cwd": std::env::current_dir().ok(),
        "command": clip_command(&args.command),
    });
    let payload = serde_json::to_vec(&body).map_err(|err| err.to_string())?;
    let client = reqwest::Client::new();
    let response = client
        .post(url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .body(payload)
        .send()
        .await
        .map_err(|err| format!("kas exec: {err}"))?;
    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .map_err(|err| format!("kas exec: {err}"))?;
    parse_reply(status, &bytes)
}

fn parse_reply(status: StatusCode, bytes: &[u8]) -> Result<ResolveReply, String> {
    if status == StatusCode::OK {
        let body: ReadyBody = serde_json::from_slice(bytes)
            .map_err(|_| "kas exec: invalid resolve reply".to_owned())?;
        let mut values = Vec::new();
        for (name, value) in body.values {
            let name = SecretName::new(name).map_err(|err| err.to_string())?;
            let value = SecretValue::new(value).map_err(|err| err.to_string())?;
            values.push((name, value));
        }
        return Ok(ResolveReply::Ready(values));
    }
    if status == StatusCode::ACCEPTED {
        let body: PendingBody = serde_json::from_slice(bytes)
            .map_err(|_| "kas exec: invalid grant reply".to_owned())?;
        return Ok(ResolveReply::Pending(body.message));
    }
    Err(error_text(bytes))
}

fn error_text(bytes: &[u8]) -> String {
    serde_json::from_slice::<ErrorBody>(bytes).map_or_else(
        |_| String::from_utf8_lossy(bytes).into_owned(),
        |body| body.error,
    )
}

async fn run_child<Out, Err>(
    argv: &[String],
    values: Vec<(SecretName, SecretValue)>,
    stdout: &mut Out,
    stderr: &mut Err,
) -> u8
where
    Out: AsyncWrite + Unpin,
    Err: AsyncWrite + Unpin,
{
    let Some((program, rest)) = argv.split_first() else {
        return fail(stderr, "kas exec: missing program", EXIT_USAGE).await;
    };
    let redactor = Redactor::new(values.iter().map(|(name, value)| (name, value)));
    let mut command = Command::new(program);
    command
        .args(rest)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, value) in &values {
        command.env(name.as_str(), value.expose());
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => return fail(stderr, &format!("kas exec: {err}"), EXIT_USAGE).await,
    };
    let child_out = child.stdout.take();
    let child_err = child.stderr.take();
    let out_pump = pump(child_out, stdout, &redactor);
    let err_pump = pump(child_err, stderr, &redactor);
    let (out_res, err_res, status) = tokio::join!(out_pump, err_pump, child.wait());
    if out_res.is_err() || err_res.is_err() {
        return EXIT_USAGE;
    }
    match status {
        Ok(status) => exit_code(status),
        Err(_) => EXIT_USAGE,
    }
}

async fn pump<R, W>(reader: Option<R>, writer: &mut W, redactor: &Redactor) -> io::Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let Some(reader) = reader else {
        return Ok(());
    };
    let mut reader = BufReader::new(reader);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        if reader.read_until(b'\n', &mut buf).await? == 0 {
            break;
        }
        write_redacted(writer, redactor, &buf).await?;
    }
    Ok(())
}

async fn write_redacted<W>(writer: &mut W, redactor: &Redactor, buf: &[u8]) -> io::Result<()>
where
    W: AsyncWrite + Unpin,
{
    let text = String::from_utf8_lossy(buf);
    let redacted = redactor.redact(&text);
    if matches!(redacted, Cow::Borrowed(_)) && std::str::from_utf8(buf).is_ok() {
        writer.write_all(buf).await?;
    } else {
        writer.write_all(redacted.as_bytes()).await?;
    }
    writer.flush().await
}

fn clip_command(argv: &[String]) -> String {
    argv.join(" ").chars().take(COMMAND_MAX).collect()
}

fn exit_code(status: ExitStatus) -> u8 {
    if let Some(code) = status.code() {
        return u8::try_from(code).unwrap_or(EXIT_USAGE);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return u8::try_from(128 + signal).unwrap_or(EXIT_USAGE);
        }
    }
    EXIT_USAGE
}

async fn fail<W: AsyncWrite + Unpin>(stderr: &mut W, message: &str, code: u8) -> u8 {
    let _ = stderr.write_all(message.as_bytes()).await;
    let _ = stderr.write_all(b"\n").await;
    let _ = stderr.flush().await;
    let _ = io::stderr().flush();
    code
}
