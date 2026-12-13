//! CLI argument parsing for `cargo xtask`.

/// Default parallel job count when `CARGO_BUILD_JOBS` is unset (shared machines).
pub(crate) const DEFAULT_JOBS: u32 = 4;

/// Subcommands understood by `cargo xtask`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// Build daemon binaries and start the nsh app.
    Run {
        /// Build and run with Cargo's release profile.
        release: bool,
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
    for arg in args {
        match arg.as_str() {
            "--release" => release = true,
            "-h" | "--help" => return Err(usage().to_owned()),
            other => return Err(format!("unknown run argument `{other}`")),
        }
    }
    Ok(XtaskCommand::Run { release })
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
    "usage: cargo xtask <ci [--jobs N] | fmt | gen-ts [--check] | run [--release]>"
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
    fn parse_rejects_unknown() {
        assert!(parse_args(&["wat".to_owned()]).is_err());
    }

    #[test]
    fn parse_run() {
        assert_eq!(
            parse_args(&["run".to_owned()]).expect("run"),
            XtaskCommand::Run { release: false }
        );
        assert_eq!(
            parse_args(&["run".to_owned(), "--release".to_owned()]).expect("run --release"),
            XtaskCommand::Run { release: true }
        );
    }

    #[test]
    fn parse_run_help_prints_usage() {
        let err = parse_args(&["run".to_owned(), "--help".to_owned()]).expect_err("run --help");
        assert!(err.contains("run [--release]"), "{err}");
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
