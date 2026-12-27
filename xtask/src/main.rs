//! Local and CI quality-gate CLI for the Kolot Agent Space workspace.
//!
//! This binary is a thin orchestrator over Cargo and other tools. It prints
//! progress to the terminal on purpose, so the workspace clippy `print_*`
//! lints are allowed here only.

#![allow(clippy::print_stdout, clippy::print_stderr)]

mod args;
mod dev;
mod dist;
mod gen_ts;
mod run;
mod steps;
mod test_kas;
mod update_e2e;

use args::{XtaskCommand, parse_args};
use run::{Error, format_duration, run_command};
use std::env;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use steps::{CiOptions, StepAction, ci_steps};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = match parse_args(&args) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    match execute(command) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn execute(command: XtaskCommand) -> Result<ExitCode, Error> {
    match command {
        XtaskCommand::Ci { jobs } => {
            run_ci(jobs)?;
            Ok(ExitCode::SUCCESS)
        }
        XtaskCommand::Fmt => {
            run_fmt()?;
            Ok(ExitCode::SUCCESS)
        }
        XtaskCommand::GenTs { check } => {
            if check {
                gen_ts::check()?;
            } else {
                gen_ts::generate()?;
            }
            Ok(ExitCode::SUCCESS)
        }
        XtaskCommand::Dist(options) => {
            dist::run_dist(&options)?;
            Ok(ExitCode::SUCCESS)
        }
        XtaskCommand::UpdateE2e { only } => {
            update_e2e::run(only.as_deref())?;
            Ok(ExitCode::SUCCESS)
        }
        XtaskCommand::Run { release, isolated } => dev::run_app(release, isolated),
    }
}

fn run_ci(jobs: u32) -> Result<(), Error> {
    let options = CiOptions { jobs };
    let mut totals: Vec<(&str, Duration)> = Vec::new();
    let gate_started = Instant::now();
    for step in ci_steps() {
        println!("==> {}", step.name);
        let step_started = Instant::now();
        match step.action {
            StepAction::Commands(build) => {
                let commands = build(options);
                if commands.is_empty() {
                    totals.push((step.name, Duration::ZERO));
                    continue;
                }
                for command in commands {
                    run_command(step.name, command)?;
                }
            }
            StepAction::InProcess(run) => {
                run()?;
            }
        }
        let duration = step_started.elapsed();
        totals.push((step.name, duration));
        println!("    ok ({})", format_duration(duration));
    }
    println!();
    println!("summary:");
    for (name, duration) in &totals {
        println!("  {name}: {}", format_duration(*duration));
    }
    println!("  total: {}", format_duration(gate_started.elapsed()));
    Ok(())
}

fn run_fmt() -> Result<(), Error> {
    run_command("fmt", run::cargo_command(["fmt", "--all"]))?;
    Ok(())
}
