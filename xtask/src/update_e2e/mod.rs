//! `cargo xtask update-e2e`: real daemons update themselves from a local release feed.
//!
//! Builds an installed version and a newer one with the release path, signs a checksum list with a
//! throwaway key the test builds trust, serves it on a free local port and drives the scenarios.

mod archive;
mod build;
mod feed;
mod proc;
mod refusals;
mod scenarios;

use crate::dist::{host_triple, workspace_dir};
use crate::run::Error;
use build::Builds;
use ed25519_dalek::SigningKey;
use feed::{Feed, Release};
use std::fs;
use std::path::Path;
use std::time::Instant;

type Result<T = ()> = std::result::Result<T, Error>;

const STEP: &str = "update-e2e";

/// A failed check of the end-to-end run.
fn fail(message: impl Into<String>) -> Error {
    Error::InProcess {
        step: STEP.to_owned(),
        message: message.into(),
    }
}

fn io_error(source: impl Into<std::io::Error>) -> Error {
    Error::Io {
        step: STEP.to_owned(),
        source: source.into(),
    }
}

/// Prints a progress line with the seconds since the run started.
fn say(message: &str) {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let seconds = START.get_or_init(Instant::now).elapsed().as_secs();
    println!("    [{seconds:>4}s] {message}");
}

/// Fails with `message` unless `condition` holds.
fn ensure(condition: bool, message: impl FnOnce() -> String) -> Result {
    if condition {
        Ok(())
    } else {
        Err(fail(message()))
    }
}

/// What every scenario shares.
struct Context {
    builds: Builds,
    feed: Feed,
    triple: String,
    /// Signs the checksum lists the test builds trust.
    key: SigningKey,
    /// A key no build trusts.
    other_key: SigningKey,
}

impl Context {
    fn zip(&self) -> bool {
        self.triple.contains("windows")
    }

    /// The archive of `version` built by hand from `entries`, named as the daemon expects.
    fn crafted(&self, version: &str, entries: &[archive::Entry<'_>]) -> Result<Release> {
        let name = crate::dist::daemon_archive_name(version, &self.triple);
        Ok(Release::new(name, archive::build(entries, self.zip())?))
    }

    /// The real archive of the newer build.
    fn next_release(&self) -> Release {
        let next = &self.builds.next;
        Release::new(next.archive_name.clone(), next.archive.clone())
    }
}

type Scenario = fn(&Context) -> Result;

const SCENARIOS: [(&str, Scenario); 4] = [
    ("update, unsupervised", scenarios::unsupervised),
    ("update, supervised exit 75", scenarios::supervised),
    ("rollback after a crash loop", scenarios::rollback),
    ("offline kas update", scenarios::offline),
];

/// Runs every scenario (or those whose name contains `only`); fails when one does.
pub(crate) fn run(only: Option<&str>) -> std::result::Result<(), Error> {
    let triple = host_triple()?;
    let root = workspace_dir().join("target").join("update-e2e");
    fs::create_dir_all(&root).map_err(io_error)?;
    let key = SigningKey::from_bytes(&persisted_seed(&root)?);
    let builds = build::build_all(&root, &triple, &hex::encode(key.verifying_key().to_bytes()))?;
    let context = Context {
        builds,
        feed: Feed::start()?,
        triple,
        key,
        other_key: SigningKey::from_bytes(&random_seed()?),
    };
    let mut failures = Vec::new();
    let mut report = Vec::new();
    let all = SCENARIOS.iter().chain(&refusals::SCENARIOS);
    for (name, scenario) in all.filter(|(name, _)| only.is_none_or(|text| name.contains(text))) {
        println!("==> {name}");
        let started = Instant::now();
        let result = scenario(&context);
        let seconds = started.elapsed().as_secs_f32();
        match result {
            Ok(()) => report.push(format!("  ok    {name} ({seconds:.1}s)")),
            Err(error) => {
                report.push(format!("  FAIL  {name} ({seconds:.1}s)"));
                failures.push(format!("{name}: {error}"));
            }
        }
    }
    println!("\nsummary:\n{}", report.join("\n"));
    if failures.is_empty() {
        Ok(())
    } else {
        Err(fail(failures.join("\n")))
    }
}

fn random_seed() -> Result<[u8; 32]> {
    let mut seed = [0_u8; 32];
    getrandom::fill(&mut seed).map_err(|err| fail(format!("no random bytes: {err}")))?;
    Ok(seed)
}

/// The throwaway trust key of this machine's test builds. It lives next to the build outputs so a
/// second run reuses them instead of rebuilding the daemon; it signs nothing but local test feeds.
fn persisted_seed(root: &Path) -> Result<[u8; 32]> {
    let file = root.join("test-key.seed");
    let stored = fs::read_to_string(&file)
        .ok()
        .and_then(|text| hex::decode(text.trim()).ok())
        .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok());
    if let Some(seed) = stored {
        return Ok(seed);
    }
    let seed = random_seed()?;
    fs::write(&file, hex::encode(seed)).map_err(io_error)?;
    Ok(seed)
}
