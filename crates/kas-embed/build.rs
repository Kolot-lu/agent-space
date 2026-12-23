//! Links Apple's compiler runtime on macOS.
//!
//! The prebuilt ONNX Runtime references `___isPlatformVersionAtLeast` (Core ML availability
//! checks), which only the clang runtime provides. Rust links with `-nodefaultlibs`, so a
//! release binary would fail to link without it.

use std::env;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return ExitCode::SUCCESS;
    }
    match clang_runtime_dir() {
        Ok(dir) => {
            println!("cargo:rustc-link-search=native={}", dir.display());
            println!("cargo:rustc-link-lib=static=clang_rt.osx");
            ExitCode::SUCCESS
        }
        Err(reason) => {
            println!("cargo::error=cannot find the clang runtime (libclang_rt.osx.a): {reason}");
            println!(
                "cargo::error=install Xcode or the command line tools: xcode-select --install"
            );
            ExitCode::FAILURE
        }
    }
}

/// Folder with `libclang_rt.osx.a`, found through `clang --print-resource-dir`.
fn clang_runtime_dir() -> Result<PathBuf, String> {
    let mut reasons = Vec::new();
    for mut command in [clang_via_xcrun(), Command::new("clang")] {
        command.arg("--print-resource-dir");
        match command.output() {
            Ok(output) if output.status.success() => {
                let resource = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                let dir = PathBuf::from(resource).join("lib").join("darwin");
                if dir.join("libclang_rt.osx.a").is_file() {
                    return Ok(dir);
                }
                reasons.push(format!("{} has no libclang_rt.osx.a", dir.display()));
            }
            Ok(output) => reasons.push(format!("clang exited with {}", output.status)),
            Err(error) => reasons.push(format!("could not run clang: {error}")),
        }
    }
    Err(reasons.join("; "))
}

fn clang_via_xcrun() -> Command {
    let mut command = Command::new("xcrun");
    command.arg("clang");
    command
}
