//! Bakes a human-readable git label into the binary (`KAS_BUILD_ID`).
//!
//! Staleness for rebuild detection is handled at runtime from the executable's
//! mtime/size — this script only needs to refresh when git HEAD moves.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    // The target triple names the release archive this binary updates itself from.
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_owned());
    println!("cargo:rustc-env=KAS_TARGET_TRIPLE={target}");
    println!("cargo:rerun-if-env-changed=KAS_BUILD_ID");
    if let Ok(forced) = std::env::var("KAS_BUILD_ID")
        && !forced.is_empty()
    {
        println!("cargo:rustc-env=KAS_BUILD_ID={forced}");
        return;
    }
    watch_git_refs();
    let label = git_short_hash().unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=KAS_BUILD_ID={label}");
}

fn git_short_hash() -> Option<String> {
    let hash = run_git(&["rev-parse", "--short=12", "HEAD"])?;
    if hash.is_empty() { None } else { Some(hash) }
}

fn watch_git_refs() {
    let Some(git_dir) = git_common_dir() else {
        return;
    };
    let head = git_dir.join("HEAD");
    println!("cargo:rerun-if-changed={}", head.display());
    if let Ok(contents) = std::fs::read_to_string(&head) {
        let trimmed = contents.trim();
        if let Some(rel) = trimmed.strip_prefix("ref: ") {
            println!("cargo:rerun-if-changed={}", git_dir.join(rel).display());
        }
    }
    println!(
        "cargo:rerun-if-changed={}",
        git_dir.join("packed-refs").display()
    );
}

fn git_common_dir() -> Option<PathBuf> {
    let out = run_git(&["rev-parse", "--git-common-dir"])?;
    let path = Path::new(&out);
    if path.is_absolute() {
        Some(path.to_path_buf())
    } else {
        // Relative to the package directory (crates/kas-daemon).
        Some(Path::new(".").join(path))
    }
}

fn run_git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout)
        .ok()
        .map(|s| s.trim().to_owned())
}
