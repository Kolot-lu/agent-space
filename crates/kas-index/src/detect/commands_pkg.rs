//! `package.json` script commands and the npm/pnpm/yarn runner.

use super::commands::cmd;
use super::walk::{FileHit, read_hit};
use crate::error::IndexError;
use kas_domain::{CommandFound, CommandKind};
use serde_json::Value;
use std::path::Path;

pub(super) fn package_commands(
    root: &Path,
    file: &FileHit,
    found: &mut Vec<CommandFound>,
) -> Result<(), IndexError> {
    let Some(text) = read_hit(file)? else {
        return Ok(());
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return Ok(());
    };
    let Some(scripts) = value.get("scripts").and_then(Value::as_object) else {
        return Ok(());
    };
    let runner = js_runner(file.abs.parent().unwrap_or(root), root);
    push_script(scripts, "test", CommandKind::Test, runner, file, found);
    push_script(scripts, "lint", CommandKind::Lint, runner, file, found);
    push_script(scripts, "build", CommandKind::Build, runner, file, found);
    if scripts.contains_key("format") {
        push_script(scripts, "format", CommandKind::Format, runner, file, found);
    } else {
        push_script(scripts, "fmt", CommandKind::Format, runner, file, found);
    }
    Ok(())
}

fn push_script(
    scripts: &serde_json::Map<String, Value>,
    name: &str,
    kind: CommandKind,
    runner: &str,
    file: &FileHit,
    found: &mut Vec<CommandFound>,
) {
    if scripts.contains_key(name) {
        found.push(cmd(kind, &format!("{runner} run {name}"), file));
    }
}

fn js_runner(start: &Path, root: &Path) -> &'static str {
    let mut dir = start.to_path_buf();
    loop {
        if dir.join("pnpm-lock.yaml").is_file() {
            return "pnpm";
        }
        if dir.join("yarn.lock").is_file() {
            return "yarn";
        }
        if dir == root {
            break;
        }
        let Some(parent) = dir.parent() else {
            break;
        };
        if parent != root && !parent.starts_with(root) {
            break;
        }
        dir = parent.to_path_buf();
    }
    "npm"
}
