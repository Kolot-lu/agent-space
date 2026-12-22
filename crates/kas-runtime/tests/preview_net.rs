//! The real listening-socket and process adapters against a server started by the test.

// The skip reason and the scan time must show in the test log.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use kas_app::testing::{FakeAgentRoots, rejecting_memory_deps, save_named_agent};
use kas_app::{
    AgentRoot, EventBus, Exclusions, ListeningPorts, PreviewPorts, PreviewService, ProcessInfo,
    ProjectScope, ServerState,
};
use kas_domain::{AgentKind, BindScope, ProjectId};
use kas_runtime::{OsListeningPorts, SysinfoProcessInfo};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use uuid::Uuid;

const LISTENER: &str = "import socket,time\ns=socket.socket()\ns.bind(('127.0.0.1',0))\ns.listen()\nprint(s.getsockname()[1],flush=True)\ntime.sleep(120)";

struct Listener {
    child: Child,
    port: u16,
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Starts a loopback listener in a child process, or `None` (with the reason printed) when the
/// machine has no `python3`.
fn start_listener() -> Option<Listener> {
    let spawned = Command::new("python3")
        .args(["-c", LISTENER])
        .stdout(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(err) => {
            println!("skipped: python3 is not available to start a test listener ({err})");
            return None;
        }
    };
    let stdout = child.stdout.take().expect("stdout");
    let mut line = String::new();
    BufReader::new(stdout)
        .read_line(&mut line)
        .expect("port line");
    let port = line.trim().parse().expect("port number");
    Some(Listener { child, port })
}

#[test]
fn the_adapter_finds_the_listener_with_its_pid() {
    let Some(listener) = start_listener() else {
        return;
    };
    let sockets = OsListeningPorts::new().listening().expect("listing");
    let found = sockets
        .iter()
        .find(|socket| socket.port == listener.port)
        .expect("listener is listed");
    assert_eq!(found.pid, listener.child.id());
    assert_eq!(found.bind, BindScope::Loopback);
}

#[test]
fn the_process_snapshot_knows_parent_cwd_and_arguments() {
    let Some(listener) = start_listener() else {
        return;
    };
    let procs = SysinfoProcessInfo::new();
    procs.refresh();
    let pid = listener.child.id();
    assert_eq!(procs.parents().get(&pid), Some(&std::process::id()));
    assert!(procs.cwd(pid).is_some());
    let argv = procs.cmdline(pid);
    assert!(argv.iter().any(|arg| arg == "-c"), "{argv:?}");
}

#[tokio::test]
async fn the_service_attributes_the_listener_to_the_root_pid() {
    let Some(listener) = start_listener() else {
        return;
    };
    let bus: Arc<dyn EventBus> = Arc::new(kas_app::testing::RecordingEventBus::new());
    let deps = rejecting_memory_deps(bus);
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    let agent = save_named_agent(&deps, project, "alpha", AgentKind::Worker).await;
    let other = save_named_agent(&deps, project, "beta", AgentKind::Worker).await;
    let roots = Arc::new(FakeAgentRoots::default());
    roots.set(vec![
        AgentRoot {
            agent,
            pids: vec![std::process::id()],
            dirs: Vec::new(),
        },
        AgentRoot {
            agent: other,
            pids: vec![u32::MAX - 1],
            dirs: Vec::new(),
        },
    ]);
    let service = PreviewService::new(
        deps,
        PreviewPorts {
            listening: Arc::new(OsListeningPorts::new()),
            procs: Arc::new(SysinfoProcessInfo::new()),
            roots,
        },
        Exclusions::new(None, []),
    );
    let started = std::time::Instant::now();
    let servers = service
        .list(ProjectScope::Owner, agent)
        .await
        .expect("list");
    println!("one scan with listing took {:?}", started.elapsed());
    let ours = servers
        .iter()
        .find(|server| server.port == listener.port)
        .expect("listener attributed to the root pid");
    assert_eq!(ours.pid, listener.child.id());
    assert_eq!(ours.state, ServerState::Up);
    let others = service
        .list(ProjectScope::Owner, other)
        .await
        .expect("other");
    assert_eq!(others, Vec::new());
}
