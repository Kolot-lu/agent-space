//! Coarse command classification from argv.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Coarse class. Test/E2e/Build are heavy and go through the queue; Server/Other start at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandClass {
    /// Unit/integration test runner.
    Test,
    /// End-to-end suite.
    E2e,
    /// Compile / typecheck / lint build.
    Build,
    /// Long-lived dev server.
    Server,
    /// Anything else.
    Other,
}

impl CommandClass {
    /// Whether the class must go through the heavy-command queue.
    #[must_use]
    pub const fn is_heavy(self) -> bool {
        matches!(self, Self::Test | Self::E2e | Self::Build)
    }
}

/// Pure guess from argv when the caller gives no class.
#[must_use]
pub fn classify_command(argv: &[String]) -> CommandClass {
    let Some(program) = argv.first().map(|s| basename(s)) else {
        return CommandClass::Other;
    };
    let tail: Vec<&str> = argv.iter().skip(1).map(String::as_str).collect();
    if is_e2e(&program, &tail) {
        return CommandClass::E2e;
    }
    if is_test(&program, &tail) {
        return CommandClass::Test;
    }
    if is_build(&program, &tail) {
        return CommandClass::Build;
    }
    if is_server(&program, &tail) {
        return CommandClass::Server;
    }
    CommandClass::Other
}

fn basename(program: &str) -> String {
    Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(program)
        .to_ascii_lowercase()
}

fn is_package_manager(program: &str) -> bool {
    matches!(program, "npm" | "pnpm" | "yarn" | "bun" | "npx")
}

fn script_token<'a>(tail: &'a [&str]) -> Option<&'a str> {
    if let ["run", "-s", script, ..] = tail {
        return Some(script);
    }
    if let ["run", script, ..] = tail {
        return Some(script);
    }
    match tail {
        [script, ..] if !script.starts_with('-') => Some(*script),
        _ => None,
    }
}

fn contains_e2e(text: &str) -> bool {
    text.to_ascii_lowercase().contains("e2e")
}

fn is_e2e(program: &str, tail: &[&str]) -> bool {
    if matches!(program, "playwright" | "cypress") {
        return true;
    }
    if program == "npx" && matches!(tail.first().copied(), Some("playwright" | "cypress")) {
        return true;
    }
    if is_package_manager(program)
        && let Some(script) = script_token(tail)
    {
        return contains_e2e(script);
    }
    false
}

fn is_test(program: &str, tail: &[&str]) -> bool {
    if matches!(
        program,
        "pytest" | "jest" | "vitest" | "nextest" | "mocha" | "ava"
    ) {
        return true;
    }
    match program {
        "cargo" => matches!(tail.first().copied(), Some("test" | "nextest")),
        "go" => tail.first().copied() == Some("test"),
        "python" | "python3" => {
            tail.first().copied() == Some("-m") && tail.get(1).copied() == Some("pytest")
        }
        pm if is_package_manager(pm) => {
            matches!(
                tail,
                ["test", ..] | ["run", "test", ..] | ["run", "-s", "test", ..]
            )
        }
        _ => false,
    }
}

fn is_build(program: &str, tail: &[&str]) -> bool {
    if matches!(program, "tsc" | "webpack" | "esbuild" | "rollup") {
        return true;
    }
    match program {
        "cargo" => matches!(tail.first().copied(), Some("build" | "check" | "clippy")),
        "nsh" => tail.first().copied() == Some("build"),
        pm if is_package_manager(pm) => {
            matches!(tail, ["run", "build", ..] | ["run", "-s", "build", ..])
        }
        _ => false,
    }
}

fn is_server(program: &str, tail: &[&str]) -> bool {
    if matches!(program, "dev" | "serve" | "start") {
        return true;
    }
    if is_package_manager(program) {
        return matches!(
            tail,
            ["start" | "dev" | "serve", ..]
                | ["run", "start" | "dev" | "serve", ..]
                | ["run", "-s", "start" | "dev" | "serve", ..]
        );
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn classify_table() {
        let cases: &[(&[&str], CommandClass)] = &[
            (&["cargo", "test"], CommandClass::Test),
            (&["cargo", "test", "-p", "kas-domain"], CommandClass::Test),
            (&["cargo", "nextest", "run"], CommandClass::Test),
            (&["pytest"], CommandClass::Test),
            (&["python", "-m", "pytest"], CommandClass::Test),
            (&["go", "test", "./..."], CommandClass::Test),
            (&["jest"], CommandClass::Test),
            (&["vitest", "run"], CommandClass::Test),
            (&["npm", "test"], CommandClass::Test),
            (&["pnpm", "test"], CommandClass::Test),
            (&["yarn", "test"], CommandClass::Test),
            (&["bun", "test"], CommandClass::Test),
            (&["npm", "run", "test"], CommandClass::Test),
            (&["playwright", "test"], CommandClass::E2e),
            (&["cypress", "run"], CommandClass::E2e),
            (&["npm", "run", "e2e"], CommandClass::E2e),
            (&["pnpm", "run", "test:e2e"], CommandClass::E2e),
            (&["cargo", "build"], CommandClass::Build),
            (&["cargo", "check"], CommandClass::Build),
            (&["cargo", "clippy"], CommandClass::Build),
            (&["tsc", "-b"], CommandClass::Build),
            (&["npm", "run", "build"], CommandClass::Build),
            (&["pnpm", "run", "build"], CommandClass::Build),
            (&["nsh", "build"], CommandClass::Build),
            (&["npm", "run", "dev"], CommandClass::Server),
            (&["pnpm", "start"], CommandClass::Server),
            (&["yarn", "run", "serve"], CommandClass::Server),
            (&["cargo", "run"], CommandClass::Other),
            (&["ls", "-la"], CommandClass::Other),
            (&["/usr/bin/cargo", "test"], CommandClass::Test),
            (&[], CommandClass::Other),
        ];
        for (parts, expected) in cases {
            assert_eq!(classify_command(&argv(parts)), *expected, "argv={parts:?}");
        }
    }

    #[test]
    fn heavy_flags() {
        assert!(CommandClass::Test.is_heavy());
        assert!(CommandClass::E2e.is_heavy());
        assert!(CommandClass::Build.is_heavy());
        assert!(!CommandClass::Server.is_heavy());
        assert!(!CommandClass::Other.is_heavy());
    }
}
