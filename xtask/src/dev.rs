//! Build daemon binaries and launch the nsh desktop app.

mod run_folder;

use crate::args::default_jobs;
use crate::run::{
    self, Error, cargo_with_jobs, run_command, run_command_status, tool_is_available,
};
use std::env;
use std::ffi::OsString;
use std::fs::{File, TryLockError};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus};

/// Ports of the installed app: the daemon and the `kas connect` sidecar.
const LIVE_PORTS: [u16; 2] = [7420, 7430];
/// First port and number of three-port blocks (daemon, sidecar, nsh dev server) for checkouts.
const PORT_RANGE_START: u16 = 20_000;
const PORT_BLOCKS: u16 = 3_333;
/// Variables an isolated app must not inherit: each could point it, or its daemon, at the live
/// instance or at another build.
const INHERITED_LIVE_ENV: [&str; 7] = [
    "KAS_AGENT_TOKEN",
    "KAS_BINARY",
    "KAS_INSTALL_DIR",
    "KAS_MCP_URL",
    "KAS_SUPERVISED",
    "KAS_UI_TOKEN",
    "KAS_UPDATE_FEED",
];
/// The daemon's data dir lock (`kas-daemon`): held while this checkout's daemon runs.
const DAEMON_LOCK_FILE: &str = "daemon.lock";

/// Build `kas` and `fake-acp-agent`, then start the app with copies of them on `PATH`.
/// `isolated` gives the app its own data dir, ports and secret store.
pub(crate) fn run_app(release: bool, isolated: bool) -> Result<ExitCode, Error> {
    if !tool_is_available("nsh") {
        return Err(Error::MissingTool {
            tool: "nsh".to_owned(),
            install: run::install_hint("nsh"),
        });
    }
    let host = nsh_host_target()?;
    let workspace = workspace_dir();
    // Settled before the build, so a bad `KAS_PORT` fails at once.
    let instance = if isolated {
        let instance = isolated_instance(&workspace, env::var("KAS_PORT").ok())?;
        check_ports(&instance)?;
        Some(instance)
    } else {
        None
    };
    let jobs = default_jobs();
    let mut build = cargo_with_jobs(
        ["build", "-p", "kas-daemon", "-p", "kas-providers", "--bins"],
        jobs,
    );
    if release {
        build.arg("--release");
    }
    build.current_dir(&workspace);
    run_command("build", build)?;
    let target = target_dir(&workspace);
    let profile = if release { "release" } else { "debug" };
    let binaries = run_folder::run_folder(&target, profile, isolated);
    run_folder::stage(&target.join(profile), &binaries)?;
    let mut app = Command::new("nsh");
    app.args(["run", ".", "--target", host]);
    app.current_dir(workspace.join("app"));
    app.env("PATH", prefixed_path(&binaries)?);
    if let Some(instance) = instance {
        isolate(&mut app, &instance)?;
    }
    let status = run_command_status("nsh", app)?;
    Ok(exit_code_from_status(status))
}

fn nsh_host_target() -> Result<&'static str, Error> {
    match env::consts::OS {
        "macos" => Ok("macos"),
        "linux" => Ok("linux"),
        "windows" => Ok("windows"),
        other => Err(Error::UnsupportedOs {
            os: other.to_owned(),
        }),
    }
}

/// The checkout root, without `..`: the app's file grants compare absolute paths as written.
fn workspace_dir() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap_or(manifest).to_path_buf()
}

#[derive(Debug, PartialEq, Eq)]
struct IsolatedInstance {
    /// Must stay the folder `app/nsh.json` grants; it cannot leave the app folder.
    data_dir: PathBuf,
    port: u16,
}

fn isolated_instance(
    workspace: &Path,
    port_override: Option<String>,
) -> Result<IsolatedInstance, Error> {
    let port = match port_override.filter(|value| !value.is_empty()) {
        Some(value) => parse_port(&value)?,
        None => checkout_port(workspace),
    };
    Ok(IsolatedInstance {
        data_dir: workspace.join("app").join("target").join("kas-isolated"),
        port,
    })
}

/// A port of its own per checkout, the same on every run, so a restart finds its daemon.
fn checkout_port(workspace: &Path) -> u16 {
    // FNV-1a: stable across toolchains, unlike the standard hasher.
    let hash = workspace
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
    let block = u16::try_from(hash % u64::from(PORT_BLOCKS)).unwrap_or(0);
    PORT_RANGE_START + block * 3
}

fn parse_port(value: &str) -> Result<u16, Error> {
    value
        .parse::<u16>()
        .ok()
        .filter(|port| {
            port.checked_add(2)
                .is_some_and(|last| !LIVE_PORTS.iter().any(|live| (*port..=last).contains(live)))
        })
        .filter(|port| *port > 0)
        .ok_or_else(|| Error::InProcess {
            step: "run".to_owned(),
            message: format!(
                "KAS_PORT `{value}` cannot be used: it and the next two ports must be valid \
                 and not include 7420 or 7430"
            ),
        })
}

/// Fails when a port is taken by something else. While this checkout's own daemon runs, the
/// daemon and sidecar ports are its own and are not checked.
fn check_ports(instance: &IsolatedInstance) -> Result<(), Error> {
    let first = if daemon_running(&instance.data_dir) {
        2
    } else {
        0
    };
    for port in (first..3).map(|offset| instance.port + offset) {
        if let Err(err) = TcpListener::bind((Ipv4Addr::LOCALHOST, port)) {
            return Err(Error::InProcess {
                step: "run".to_owned(),
                message: format!(
                    "port {port} is not free ({err}); set KAS_PORT to another first port"
                ),
            });
        }
    }
    Ok(())
}

fn daemon_running(data_dir: &Path) -> bool {
    File::open(data_dir.join(DAEMON_LOCK_FILE))
        .is_ok_and(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
}

fn isolate(app: &mut Command, instance: &IsolatedInstance) -> Result<(), Error> {
    std::fs::create_dir_all(&instance.data_dir).map_err(|err| Error::InProcess {
        step: "run".to_owned(),
        message: format!("could not create {}: {err}", instance.data_dir.display()),
    })?;
    // Without an explicit port nsh may replace the dev session of another checkout.
    app.args(["--port", &(instance.port + 2).to_string()]);
    for name in INHERITED_LIVE_ENV {
        app.env_remove(name);
    }
    app.env("KAS_DEV_ISOLATED", "1")
        .env("KAS_DATA_DIR", &instance.data_dir)
        .env("KAS_PORT", instance.port.to_string())
        .env("KAS_SECRETS_BACKEND", "file");
    Ok(())
}

/// Cargo's target folder; a relative `CARGO_TARGET_DIR` counts from the build's folder.
fn target_dir(workspace: &Path) -> PathBuf {
    env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| workspace.join("target"), |dir| workspace.join(dir))
}

fn prefixed_path(bin_dir: &Path) -> Result<OsString, Error> {
    let mut dirs = vec![bin_dir.to_path_buf()];
    if let Some(inherited) = env::var_os("PATH") {
        dirs.extend(env::split_paths(&inherited));
    }
    env::join_paths(dirs).map_err(|err| Error::InProcess {
        step: "run".to_owned(),
        message: format!("could not build PATH: {err}"),
    })
}

fn exit_code_from_status(status: ExitStatus) -> ExitCode {
    status
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .map_or(ExitCode::FAILURE, ExitCode::from)
}

#[cfg(test)]
mod tests {
    use super::{
        DAEMON_LOCK_FILE, INHERITED_LIVE_ENV, IsolatedInstance, check_ports, checkout_port,
        isolate, isolated_instance, nsh_host_target,
    };
    use std::ffi::OsStr;
    use std::fs::File;
    use std::net::{Ipv4Addr, TcpListener};
    use std::path::Path;
    use std::process::Command;

    #[test]
    fn checkout_port_is_stable_and_in_range() {
        for path in ["/work/a", "/work/b", "/work/a/.kas/worktrees/ui-1"] {
            let port = checkout_port(Path::new(path));
            assert_eq!(port, checkout_port(Path::new(path)));
            assert!((20_000..=29_996).contains(&port), "{port}");
        }
        assert_ne!(
            checkout_port(Path::new("/work/a")),
            checkout_port(Path::new("/work/b"))
        );
    }

    #[test]
    fn isolated_port_can_be_overridden_but_never_reaches_the_live_ports() {
        let workspace = Path::new("/work/a");
        let chosen = isolated_instance(workspace, Some("9000".to_owned())).expect("port");
        assert_eq!(chosen.port, 9000);
        for bad in ["7418", "7420", "7428", "7430", "0", "65534", "x"] {
            isolated_instance(workspace, Some(bad.to_owned())).expect_err(bad);
        }
    }

    #[test]
    fn a_busy_port_is_named_unless_this_checkouts_daemon_holds_it() {
        let root = std::env::temp_dir().join(format!("xtask-ports-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("dir");
        let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
        let port = taken.local_addr().expect("addr").port();
        let instance = IsolatedInstance {
            data_dir: root.clone(),
            port,
        };
        let message = check_ports(&instance).expect_err("busy").to_string();
        assert!(message.contains(&port.to_string()), "{message}");
        assert!(message.contains("KAS_PORT"), "{message}");

        let lock = File::create(root.join(DAEMON_LOCK_FILE)).expect("lock file");
        lock.lock().expect("lock");
        // Only the dev server port is still checked; it may be taken by chance on this machine.
        if let Err(err) = check_ports(&instance) {
            assert!(err.to_string().contains(&(port + 2).to_string()), "{err}");
        }
        drop(lock);
        std::fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn isolate_sets_the_instance_environment_and_dev_server_port() {
        let root = std::env::temp_dir().join(format!("xtask-isolate-{}", std::process::id()));
        let instance = IsolatedInstance {
            data_dir: root.join("data"),
            port: 21_000,
        };
        let mut app = Command::new("nsh");
        isolate(&mut app, &instance).expect("isolate");
        let args: Vec<_> = app.get_args().collect();
        assert_eq!(args, ["--port", "21002"]);
        let envs: std::collections::HashMap<_, _> = app.get_envs().collect();
        assert_eq!(envs[OsStr::new("KAS_PORT")], Some(OsStr::new("21000")));
        assert_eq!(envs[OsStr::new("KAS_DEV_ISOLATED")], Some(OsStr::new("1")));
        assert_eq!(
            envs[OsStr::new("KAS_SECRETS_BACKEND")],
            Some(OsStr::new("file"))
        );
        assert_eq!(
            envs[OsStr::new("KAS_DATA_DIR")],
            Some(instance.data_dir.as_os_str())
        );
        for name in INHERITED_LIVE_ENV {
            assert_eq!(envs[OsStr::new(name)], None, "{name}");
        }
        std::fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn nsh_host_target_matches_known_oses() {
        let os = std::env::consts::OS;
        match os {
            "macos" | "linux" | "windows" => {
                assert_eq!(nsh_host_target().expect("host"), os);
            }
            other => {
                let err = nsh_host_target().expect_err("unsupported");
                let message = err.to_string();
                assert!(message.contains(other), "{message}");
            }
        }
    }
}
