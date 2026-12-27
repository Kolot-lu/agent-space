//! Releases that must never install: the executable stays untouched and nothing is left beside it.

use super::build::{INSTALLED, NEXT};
use super::feed::{Release, Signing, sha256_hex};
use super::proc::Host;
use super::{Context, Result, Scenario, ensure};
use std::path::Path;
use std::time::Duration;

const STUB: &[u8] = b"not a real binary";
const TIMEOUT: Duration = Duration::from_secs(120);
/// Larger than the daemon accepts (200 MiB).
const HUGE: u64 = 300 * 1024 * 1024;

pub(super) const SCENARIOS: [(&str, Scenario); 10] = [
    ("refused: bad signature", bad_signature),
    ("refused: signature by an unknown key", unknown_key),
    ("refused: wrong hash in SHA256SUMS", wrong_hash),
    ("refused: oversized archive", oversized),
    ("refused: archive with a second file", second_file),
    ("refused: archive with a `..` path", parent_path),
    ("refused: older version (downgrade)", downgrade),
    ("refused: same version (replay)", replay),
    ("refused: development build (0.0.0)", development_build),
    ("refused: build from source", build_from_source),
];

/// Publishes `releases`, runs `kas update --yes` on the installed binary and checks that it
/// ended with `expected` and changed nothing.
fn refused(
    context: &Context,
    binary: &Path,
    releases: &[Release],
    signing: &Signing<'_>,
    expected: i32,
    mention: &str,
) -> Result {
    context.feed.publish(releases, signing);
    let host = Host::new(binary, &context.feed.base())?;
    let before = host.sha()?;
    let done = host.update(&["--yes"], false)?.wait(TIMEOUT)?;
    ensure(
        done.code == Some(expected) && done.text.contains(mention),
        || {
            format!(
                "expected exit {expected} mentioning `{mention}`, got {:?}:\n{}",
                done.code, done.text
            )
        },
    )?;
    ensure(host.sha()? == before, || {
        "the executable changed".to_owned()
    })?;
    ensure(
        !host.beside(".kas.new").exists() && !host.beside("kas.prev").exists(),
        || "a staged or previous binary was left beside the executable".to_owned(),
    )?;
    ensure(!host.data.join("update-state.json").exists(), || {
        "an update record was written".to_owned()
    })?;
    ensure(
        !host.data.join("updates").join("kas").exists() && !host.data.join("kas").exists(),
        || "a file was unpacked outside the update folder".to_owned(),
    )
}

/// A refusal of a release signed by the trusted key and served as the newest one.
fn signed(context: &Context, release: Release, expected: i32, mention: &str) -> Result {
    let binary = &context.builds.installed.binary;
    refused(
        context,
        binary,
        &[release],
        &Signing::Key(&context.key),
        expected,
        mention,
    )
}

/// The newest release, but its checksum list is signed in a way the daemon must not trust.
fn untrusted(context: &Context, signing: &Signing<'_>) -> Result {
    let binary = &context.builds.installed.binary;
    let releases = [context.next_release()];
    refused(context, binary, &releases, signing, 1, "signature")
}

fn bad_signature(context: &Context) -> Result {
    untrusted(context, &Signing::Tampered(&context.key))
}

fn unknown_key(context: &Context) -> Result {
    untrusted(context, &Signing::Key(&context.other_key))
}

fn wrong_hash(context: &Context) -> Result {
    let mut release = context.next_release();
    release.listed_hash = Some(sha256_hex(b"some other archive"));
    signed(context, release, 1, "hash does not match")
}

fn oversized(context: &Context) -> Result {
    let mut release = context.crafted(NEXT, &[("kas", STUB)])?;
    release.claimed_len = Some(HUGE);
    release.archive.clear();
    signed(context, release, 1, "too large")
}

fn second_file(context: &Context) -> Result {
    let release = context.crafted(NEXT, &[("kas", STUB), ("extra", b"x")])?;
    signed(context, release, 1, "unexpected update archive content")
}

fn parent_path(context: &Context) -> Result {
    let release = context.crafted(NEXT, &[("../kas", STUB)])?;
    signed(context, release, 1, "unexpected update archive content")
}

/// A well-formed release that is not newer than what is installed.
fn not_newer(context: &Context, version: &str) -> Result {
    let release = context.crafted(version, &[("kas", STUB)])?;
    signed(context, release, 2, "up to date")
}

fn downgrade(context: &Context) -> Result {
    not_newer(context, "1.0.0")
}

fn replay(context: &Context) -> Result {
    not_newer(context, INSTALLED)
}

fn development_build(context: &Context) -> Result {
    let releases = [context.next_release()];
    let binary = &context.builds.dev.binary;
    refused(
        context,
        binary,
        &releases,
        &Signing::Key(&context.key),
        1,
        "development build",
    )
}

/// A release version does not make a binary a release build.
fn build_from_source(context: &Context) -> Result {
    let releases = [context.next_release()];
    refused(
        context,
        &context.builds.from_source.binary,
        &releases,
        &Signing::Key(&context.key),
        1,
        "development build",
    )
}
