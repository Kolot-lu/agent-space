//! CLI argument parsing for `cargo xtask`.

use crate::dist::DistOptions;
use std::path::PathBuf;

/// Default parallel job count when `CARGO_BUILD_JOBS` is unset (shared machines).
pub(crate) const DEFAULT_JOBS: u32 = 4;

/// Subcommands understood by `cargo xtask`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum XtaskCommand {
    /// Full quality gate.
    Ci {
        /// Parallel job count for Cargo steps.
        jobs: u32,
    },
    /// Convenience `cargo fmt --all`.
    Fmt,
    /// Generate or check TypeScript bindings from `kas-protocol`.
    GenTs {
        /// When true, compare against checked-in files instead of writing them.
        check: bool,
    },
    /// Build a release archive of the daemon or the app and record its checksum.
    Dist(DistOptions),
    /// Update the installed daemon across two real releases on a local feed.
    UpdateE2e {
        /// Run only the scenarios whose name contains this text.
        only: Option<String>,
    },
    /// Build daemon binaries and start the nsh app.
    Run {
        /// Build and run with Cargo's release profile.
        release: bool,
        /// Run next to a working KAS: own data dir, ports and secret store.
        isolated: bool,
    },
}

/// Parse CLI arguments after the binary name.
pub(crate) fn parse_args(args: &[String]) -> Result<XtaskCommand, String> {
    let Some(subcommand) = args.first().map(String::as_str) else {
        return Err(usage().to_owned());
    };
    match subcommand {
        "ci" => parse_ci_args(&args[1..]),
        "fmt" => {
            if args.len() == 1 {
                Ok(XtaskCommand::Fmt)
            } else {
                Err("fmt takes no arguments".to_owned())
            }
        }
        "gen-ts" => parse_gen_ts_args(&args[1..]),
        "run" => parse_run_args(&args[1..]),
        "dist" => parse_dist_args(&args[1..]),
        "update-e2e" => match &args[1..] {
            [] => Ok(XtaskCommand::UpdateE2e { only: None }),
            [only] => Ok(XtaskCommand::UpdateE2e {
                only: Some(only.clone()),
            }),
            _ => Err("update-e2e takes at most one scenario filter".to_owned()),
        },
        "help" | "-h" | "--help" => Err(usage().to_owned()),
        other => Err(format!("unknown subcommand `{other}`\n{}", usage())),
    }
}

fn parse_ci_args(args: &[String]) -> Result<XtaskCommand, String> {
    let mut jobs = default_jobs();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--jobs" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "missing value for --jobs".to_owned())?;
                jobs = value
                    .parse::<u32>()
                    .map_err(|_| format!("invalid --jobs value `{value}`"))?;
                if jobs == 0 {
                    return Err("--jobs must be at least 1".to_owned());
                }
                index += 2;
            }
            other => return Err(format!("unknown ci argument `{other}`")),
        }
    }
    Ok(XtaskCommand::Ci { jobs })
}

fn parse_gen_ts_args(args: &[String]) -> Result<XtaskCommand, String> {
    let mut check = false;
    for arg in args {
        match arg.as_str() {
            "--check" => check = true,
            other => return Err(format!("unknown gen-ts argument `{other}`")),
        }
    }
    Ok(XtaskCommand::GenTs { check })
}

fn parse_run_args(args: &[String]) -> Result<XtaskCommand, String> {
    let mut release = false;
    let mut isolated = false;
    for arg in args {
        match arg.as_str() {
            "--release" => release = true,
            "--isolated" => isolated = true,
            "-h" | "--help" => return Err(usage().to_owned()),
            other => return Err(format!("unknown run argument `{other}`")),
        }
    }
    Ok(XtaskCommand::Run { release, isolated })
}

fn parse_dist_args(args: &[String]) -> Result<XtaskCommand, String> {
    let mut options = DistOptions::default();
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        if flag == "--app" || flag == "--test-key" {
            if flag == "--app" {
                options.app = true;
            } else {
                options.test_key = true;
            }
            index += 1;
            continue;
        }
        let value = args
            .get(index + 1)
            .ok_or_else(|| format!("missing value for {flag}"))?
            .clone();
        match flag {
            "--target" => options.target = Some(value),
            "--out" => options.out = Some(PathBuf::from(value)),
            "--version" => options.version = Some(value),
            other => return Err(format!("unknown dist argument `{other}`")),
        }
        index += 2;
    }
    Ok(XtaskCommand::Dist(options))
}

/// Resolve the default `--jobs` value from the environment or [`DEFAULT_JOBS`].
pub(crate) fn default_jobs() -> u32 {
    jobs_from_env_value(std::env::var("CARGO_BUILD_JOBS").ok().as_deref())
}

/// Parse a `CARGO_BUILD_JOBS`-style value; empty or invalid falls back to [`DEFAULT_JOBS`].
fn jobs_from_env_value(value: Option<&str>) -> u32 {
    value
        .and_then(|raw| raw.parse::<u32>().ok())
        .filter(|jobs| *jobs > 0)
        .unwrap_or(DEFAULT_JOBS)
}

fn usage() -> &'static str {
    "usage: cargo xtask <ci [--jobs N] | fmt | gen-ts [--check] | run [--release] [--isolated] | dist [--target T] [--out DIR] [--version V] [--app] [--test-key] | update-e2e [FILTER]>"
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_JOBS, XtaskCommand, default_jobs, jobs_from_env_value, parse_args};

    #[test]
    fn parse_ci_without_jobs_uses_default() {
        let args = vec!["ci".to_owned()];
        assert_eq!(
            parse_args(&args).expect("ci"),
            XtaskCommand::Ci {
                jobs: default_jobs()
            }
        );
    }

    #[test]
    fn parse_ci_jobs_flag() {
        let args = ["ci".to_owned(), "--jobs".to_owned(), "2".to_owned()];
        assert_eq!(
            parse_args(&args).expect("ci --jobs"),
            XtaskCommand::Ci { jobs: 2 }
        );
    }

    #[test]
    fn parse_fmt() {
        assert_eq!(
            parse_args(&["fmt".to_owned()]).expect("fmt"),
            XtaskCommand::Fmt
        );
    }

    #[test]
    fn parse_gen_ts() {
        assert_eq!(
            parse_args(&["gen-ts".to_owned()]).expect("gen-ts"),
            XtaskCommand::GenTs { check: false }
        );
        assert_eq!(
            parse_args(&["gen-ts".to_owned(), "--check".to_owned()]).expect("gen-ts --check"),
            XtaskCommand::GenTs { check: true }
        );
    }

    #[test]
    fn parse_dist_flags() {
        let args: Vec<String> = [
            "dist",
            "--target",
            "t",
            "--out",
            "o",
            "--version",
            "v1",
            "--app",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        let XtaskCommand::Dist(options) = parse_args(&args).expect("dist") else {
            panic!("not dist");
        };
        assert_eq!(options.target.as_deref(), Some("t"));
        assert_eq!(options.out, Some(std::path::PathBuf::from("o")));
        assert_eq!(options.version.as_deref(), Some("v1"));
        assert!(options.app);
        assert!(parse_args(&["dist".to_owned(), "--out".to_owned()]).is_err());
    }

    #[test]
    fn parse_dist_test_key_and_update_e2e() {
        let XtaskCommand::Dist(options) =
            parse_args(&["dist".to_owned(), "--test-key".to_owned()]).expect("dist --test-key")
        else {
            panic!("not dist");
        };
        assert!(options.test_key && !options.app);
        assert_eq!(
            parse_args(&["update-e2e".to_owned()]).expect("update-e2e"),
            XtaskCommand::UpdateE2e { only: None }
        );
        assert_eq!(
            parse_args(&["update-e2e".to_owned(), "rollback".to_owned()]).expect("filter"),
            XtaskCommand::UpdateE2e {
                only: Some("rollback".to_owned())
            }
        );
        assert!(parse_args(&["update-e2e".to_owned(), "a".to_owned(), "b".to_owned()]).is_err());
    }

    #[test]
    fn parse_rejects_unknown() {
        assert!(parse_args(&["wat".to_owned()]).is_err());
    }

    #[test]
    fn parse_run() {
        assert_eq!(
            parse_args(&["run".to_owned()]).expect("run"),
            XtaskCommand::Run {
                release: false,
                isolated: false
            }
        );
        assert_eq!(
            parse_args(&["run".to_owned(), "--release".to_owned()]).expect("run --release"),
            XtaskCommand::Run {
                release: true,
                isolated: false
            }
        );
        assert_eq!(
            parse_args(&["run".to_owned(), "--isolated".to_owned()]).expect("run --isolated"),
            XtaskCommand::Run {
                release: false,
                isolated: true
            }
        );
    }

    #[test]
    fn parse_run_help_prints_usage() {
        let err = parse_args(&["run".to_owned(), "--help".to_owned()]).expect_err("run --help");
        assert!(err.contains("run [--release] [--isolated]"), "{err}");
    }

    #[test]
    fn parse_run_rejects_unknown_flag() {
        assert!(parse_args(&["run".to_owned(), "--jobs".to_owned()]).is_err());
    }

    #[test]
    fn jobs_default_from_env_value() {
        assert_eq!(jobs_from_env_value(Some("3")), 3);
        assert_eq!(jobs_from_env_value(Some("0")), DEFAULT_JOBS);
        assert_eq!(jobs_from_env_value(Some("nope")), DEFAULT_JOBS);
        assert_eq!(jobs_from_env_value(None), DEFAULT_JOBS);
    }
}
