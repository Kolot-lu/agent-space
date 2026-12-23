#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::{Os, RestartEnv, RestartPlan, SUPERVISED_EXIT_CODE, restart_plan};
use std::ffi::OsString;
use std::path::PathBuf;

fn env(supervised: bool) -> RestartEnv {
    RestartEnv {
        supervised,
        exe: PathBuf::from("/opt/kas/kas"),
        argv: vec![OsString::from("serve"), OsString::from("--bind")],
    }
}

#[test]
fn exit_code_is_the_one_units_restart_on() {
    assert_eq!(SUPERVISED_EXIT_CODE, 75);
}

#[test]
fn supervised_always_exits_for_the_supervisor() {
    assert_eq!(
        restart_plan(&env(true), Os::Unix),
        RestartPlan::ExitSupervised
    );
    assert_eq!(
        restart_plan(&env(true), Os::Windows),
        RestartPlan::ExitSupervised
    );
}

#[test]
fn unsupervised_unix_execs_itself_with_the_same_argv() {
    let plan = restart_plan(&env(false), Os::Unix);
    assert_eq!(
        plan,
        RestartPlan::ExecSelf {
            exe: PathBuf::from("/opt/kas/kas"),
            argv: env(false).argv,
        }
    );
}

#[test]
fn unsupervised_windows_spawns_detached() {
    let plan = restart_plan(&env(false), Os::Windows);
    assert_eq!(
        plan,
        RestartPlan::SpawnDetached {
            exe: PathBuf::from("/opt/kas/kas"),
            argv: env(false).argv,
        }
    );
}

#[test]
fn supervision_comes_from_the_flag_or_the_env() {
    let new = |argv: &[&str], env| {
        let argv = argv.iter().map(OsString::from).collect();
        RestartEnv::new(PathBuf::from("/opt/kas/kas"), argv, env).supervised
    };
    assert!(new(&["serve", "--supervised"], false));
    assert!(new(&["serve"], true));
    assert!(!new(&["serve"], false));
    assert!(!new(&["serve", "--supervised-not"], false));
}
