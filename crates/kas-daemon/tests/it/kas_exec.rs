//! In-process `kas exec` against a composed daemon.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use crate::common::compose;
use kas_daemon::{ExecArgs, run_exec_io};
use kas_mcp::{McpCaller, ToolsetKind};
use kas_protocol::{
    AgentKind, Command, CommandOutput, Outcome, PermissionMode, ProjectId, RequestId,
    RoleFilterDto, SecretScopeDto, SensitiveString,
};
use kas_server::testing::{connect, send_request};
use std::str::FromStr;

const VALUE: &str = "fake-kas-exec-value";

struct Boot {
    addr: std::net::SocketAddr,
    _tokens: std::sync::Arc<kas_mcp::TokenRegistry>,
    ws: kas_server::testing::WsStream,
    project: ProjectId,
    _data: tempfile::TempDir,
    _git: tempfile::TempDir,
}

async fn boot() -> Boot {
    let data = tempfile::tempdir().expect("data");
    let options = crate::common::compose_options(&data, "ui-token");
    let composed = compose(options).await.expect("compose");
    let (tokens, addr) = crate::common::serve_composed(composed);
    let mut ws = connect(&format!("ws://{addr}/ui")).await;
    crate::common::hello_and_welcome(&mut ws, "ui-token").await;
    let (git, project) = crate::common::create_project(&mut ws, "exec").await;
    send_request(
        &mut ws,
        RequestId(10),
        Command::SpawnAgent {
            project: project.clone(),
            agent: {
                let mut agent = crate::common::relay_agent("worker", AgentKind::Worker);
                agent.permission_mode = PermissionMode::Manual;
                agent
            },
        },
    )
    .await;
    let agent = match await_ok(&mut ws, RequestId(10)).await {
        CommandOutput::Agent { agent } => agent.id.as_str().to_owned(),
        other => panic!("spawn: {other:?}"),
    };
    tokens
        .insert(
            "exec-worker",
            McpCaller {
                agent_id: kas_domain::AgentId::from_str(&agent).expect("agent"),
                project_id: kas_domain::ProjectId::from_str(project.as_str()).expect("project"),
                toolset: ToolsetKind::Worker,
            },
        )
        .expect("token");
    send_request(
        &mut ws,
        RequestId(11),
        Command::CreateSecret {
            project: project.clone(),
            name: "EXEC_TOKEN".into(),
            description: "exec".into(),
            scope: SecretScopeDto::Project,
            env: "default".into(),
            value: SensitiveString::new(VALUE),
            roles: None,
        },
    )
    .await;
    let _ = await_ok(&mut ws, RequestId(11)).await;
    Boot {
        addr,
        _tokens: tokens,
        ws,
        project,
        _data: data,
        _git: git,
    }
}

async fn await_ok(ws: &mut kas_server::testing::WsStream, id: RequestId) -> CommandOutput {
    loop {
        if let kas_protocol::ServerMessage::Response { id: got, outcome } =
            kas_server::testing::recv_server(ws).await
            && got == id
        {
            return match outcome {
                Outcome::Success { output } => output,
                Outcome::Failure { error } => panic!("failure: {error:?}"),
            };
        }
    }
}

fn args(program: &str, rest: &[&str]) -> ExecArgs {
    let mut command = vec![program.to_owned()];
    command.extend(rest.iter().map(|item| (*item).to_owned()));
    ExecArgs {
        secrets: vec!["EXEC_TOKEN".into()],
        env: None,
        repo: None,
        command,
    }
}

async fn run(boot: &Boot, args: ExecArgs) -> (u8, String, String) {
    let (code, stdout, stderr) = run_bytes(boot, args).await;
    let out = String::from_utf8_lossy(&stdout).into_owned();
    let err = String::from_utf8_lossy(&stderr).into_owned();
    (code, out, err)
}

async fn run_bytes(boot: &Boot, args: ExecArgs) -> (u8, Vec<u8>, Vec<u8>) {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let url = format!("http://{}", boot.addr);
    let code = run_exec_io(
        args,
        Some(&url),
        Some("exec-worker"),
        &mut stdout,
        &mut stderr,
    )
    .await;
    (code, stdout, stderr)
}

#[cfg(unix)]
fn length_cmd() -> (&'static str, Vec<&'static str>) {
    ("sh", vec!["-c", "printf %s \"$EXEC_TOKEN\" | wc -c"])
}

#[cfg(windows)]
fn length_cmd() -> (&'static str, Vec<&'static str>) {
    (
        "cmd",
        vec![
            "/C",
            "powershell -NoProfile -Command $env:EXEC_TOKEN.Length",
        ],
    )
}

#[cfg(unix)]
fn echo_cmd() -> (&'static str, Vec<&'static str>) {
    (
        "sh",
        vec![
            "-c",
            "printf %s \"$EXEC_TOKEN\"; printf %s \"$EXEC_TOKEN\" >&2",
        ],
    )
}

#[cfg(windows)]
fn echo_cmd() -> (&'static str, Vec<&'static str>) {
    (
        "cmd",
        vec!["/C", "echo %EXEC_TOKEN% & echo %EXEC_TOKEN% 1>&2"],
    )
}

#[cfg(unix)]
fn exit_cmd() -> (&'static str, Vec<&'static str>) {
    ("sh", vec!["-c", "exit 7"])
}

#[cfg(windows)]
fn exit_cmd() -> (&'static str, Vec<&'static str>) {
    ("cmd", vec!["/C", "exit 7"])
}

#[cfg(unix)]
fn raw_cmd() -> (&'static str, Vec<&'static str>) {
    (
        "sh",
        vec![
            "-c",
            "printf 'bad\\377\\ncrlf\\r\\n%s\\n' \"$EXEC_TOKEN\"; exit 9",
        ],
    )
}

#[cfg(windows)]
fn raw_cmd() -> (&'static str, Vec<&'static str>) {
    (
        "powershell",
        vec![
            "-NoProfile",
            "-Command",
            "$o=[Console]::OpenStandardOutput(); $b=[byte[]](98,97,100,255,10,99,114,108,102,13,10); $o.Write($b,0,$b.Length); [Console]::Out.WriteLine($env:EXEC_TOKEN); exit 9",
        ],
    )
}

#[tokio::test]
async fn exec_injects_masks_and_passthrough() {
    let boot = boot().await;
    let (program, rest) = length_cmd();
    let (code, out, err) = run(&boot, args(program, &rest)).await;
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(&VALUE.len().to_string()), "{out}");
    assert!(!out.contains(VALUE), "{out}");
    assert!(!err.contains(VALUE), "{err}");

    let (program, rest) = echo_cmd();
    let (code, out, err) = run(&boot, args(program, &rest)).await;
    assert_eq!(code, 0, "{err}");
    assert!(!out.contains(VALUE), "{out}");
    assert!(!err.contains(VALUE), "{err}");
    assert!(
        out.contains("secret:EXEC_TOKEN") || out.contains("‹secret:EXEC_TOKEN›"),
        "{out}"
    );
    assert!(
        err.contains("secret:EXEC_TOKEN") || err.contains("‹secret:EXEC_TOKEN›"),
        "{err}"
    );

    let (program, rest) = exit_cmd();
    let (code, _, _) = run(&boot, args(program, &rest)).await;
    assert_eq!(code, 7);
}

#[tokio::test]
async fn exec_keeps_raw_and_crlf_lines() {
    let boot = boot().await;
    let (program, rest) = raw_cmd();
    let (code, out, err) = run_bytes(&boot, args(program, &rest)).await;
    assert_eq!(code, 9, "{}", String::from_utf8_lossy(&err));
    assert!(out.windows(3).any(|chunk| chunk == b"bad"), "{out:?}");
    assert!(out.windows(6).any(|chunk| chunk == b"crlf\r\n"), "{out:?}");
    assert!(
        !out.windows(VALUE.len())
            .any(|chunk| chunk == VALUE.as_bytes())
    );
    let text = String::from_utf8_lossy(&out);
    assert!(
        text.contains("secret:EXEC_TOKEN") || text.contains("‹secret:EXEC_TOKEN›"),
        "{text}"
    );
}

#[tokio::test]
async fn exec_pending_and_missing_env() {
    let mut boot = boot().await;
    send_request(
        &mut boot.ws,
        RequestId(20),
        Command::ListSecrets {
            project: boot.project.clone(),
            repo: None,
            env: None,
        },
    )
    .await;
    let listed = await_ok(&mut boot.ws, RequestId(20)).await;
    let secret = match listed {
        CommandOutput::Secrets { secrets } => secrets[0].id.clone(),
        other => panic!("list: {other:?}"),
    };
    send_request(
        &mut boot.ws,
        RequestId(21),
        Command::SetSecretRoles {
            secret,
            roles: RoleFilterDto::Roles {
                roles: vec!["lead".into()],
            },
        },
    )
    .await;
    let _ = await_ok(&mut boot.ws, RequestId(21)).await;
    let (program, rest) = length_cmd();
    let (code, _, err) = run(&boot, args(program, &rest)).await;
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("changeset"), "{err}");

    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = run_exec_io(args("true", &[]), None, None, &mut stdout, &mut stderr).await;
    assert_eq!(code, 2);
    let err = String::from_utf8_lossy(&stderr);
    assert!(err.contains("KAS_MCP_URL"), "{err}");
}
