//! Quality-gate steps as data: a name plus a command or in-process action.

use crate::gen_ts;
use crate::run::{self, Error};
use std::process::Command;

/// Options shared by every CI step that accepts a job count.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CiOptions {
    /// Parallel job count passed to Cargo (`--jobs`).
    pub(crate) jobs: u32,
}

/// How a CI step is executed.
pub(crate) enum StepAction {
    /// External processes built from `CiOptions`.
    Commands(fn(CiOptions) -> Vec<Command>),
    /// In-process check that returns [`Error`] on failure.
    InProcess(fn() -> Result<(), Error>),
}

/// One CI step: a printable name and the action it runs.
pub(crate) struct Step {
    /// One-line header printed before the step runs.
    pub(crate) name: &'static str,
    /// Commands or in-process work for this step.
    pub(crate) action: StepAction,
}

/// Ordered CI gate.
pub(crate) fn ci_steps() -> Vec<Step> {
    vec![
        Step {
            name: "fmt",
            action: StepAction::Commands(step_fmt),
        },
        Step {
            name: "clippy",
            action: StepAction::Commands(step_clippy),
        },
        Step {
            name: "test",
            action: StepAction::Commands(step_test),
        },
        Step {
            name: "doc",
            action: StepAction::Commands(step_doc),
        },
        Step {
            name: "gen-ts",
            action: StepAction::InProcess(gen_ts::check),
        },
        Step {
            name: "machete",
            action: StepAction::Commands(step_machete),
        },
        Step {
            name: "deny",
            action: StepAction::Commands(step_deny),
        },
        Step {
            name: "jscpd",
            action: StepAction::Commands(step_jscpd),
        },
    ]
}

fn step_fmt(_opts: CiOptions) -> Vec<Command> {
    vec![run::cargo_command(["fmt", "--all", "--", "--check"])]
}

fn step_clippy(opts: CiOptions) -> Vec<Command> {
    let mut command = run::cargo_with_jobs(
        ["clippy", "--workspace", "--all-targets", "--all-features"],
        opts.jobs,
    );
    command.args(["--", "-D", "warnings"]);
    vec![command]
}

fn step_test(opts: CiOptions) -> Vec<Command> {
    if run::tool_is_available("cargo-nextest") {
        vec![
            run::cargo_with_jobs(
                [
                    "nextest",
                    "run",
                    "--workspace",
                    "--all-features",
                    "--no-fail-fast",
                ],
                opts.jobs,
            ),
            run::cargo_with_jobs(
                ["test", "--doc", "--workspace", "--all-features"],
                opts.jobs,
            ),
        ]
    } else {
        vec![run::cargo_with_jobs(
            ["test", "--workspace", "--all-features"],
            opts.jobs,
        )]
    }
}

fn step_doc(opts: CiOptions) -> Vec<Command> {
    let mut command = run::cargo_with_jobs(
        ["doc", "--workspace", "--no-deps", "--all-features"],
        opts.jobs,
    );
    command.env("RUSTDOCFLAGS", "-D warnings");
    vec![command]
}

fn step_machete(_opts: CiOptions) -> Vec<Command> {
    // Call the binary directly: nested `cargo machete` under `cargo run` mis-parses paths.
    vec![Command::new("cargo-machete")]
}

fn step_deny(_opts: CiOptions) -> Vec<Command> {
    let mut command = Command::new("cargo-deny");
    command.arg("check");
    vec![command]
}

fn step_jscpd(_opts: CiOptions) -> Vec<Command> {
    let in_ci = std::env::var_os("CI").is_some();
    if !in_ci && !run::tool_is_available("jscpd") {
        println!("skip jscpd: not installed (install with: npm i -g jscpd)");
        return Vec::new();
    }
    // `.jscpd.json` lists future paths (e.g. `app/src`); only pass ones that exist.
    let paths = ["crates", "xtask", "app/src"]
        .into_iter()
        .filter(|path| std::path::Path::new(path).exists());
    let mut command = run::npm_tool_command("jscpd");
    command.args(["--config", ".jscpd.json"]);
    command.args(paths);
    vec![command]
}
