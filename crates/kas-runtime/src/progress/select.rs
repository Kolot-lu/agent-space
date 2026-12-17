//! Choose a progress parser from argv (same shapes as `classify_command`).

/// Which runner output format to parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParserKind {
    CargoTest,
    Nextest,
    Jest,
    Vitest,
    Playwright,
    Pytest,
    GoTest,
    CargoBuild,
}

/// Returns the parser kind for `argv`, or `None` when no known runner matches.
#[must_use]
pub(crate) fn parser_kind(argv: &[String]) -> Option<ParserKind> {
    let raw = argv.first()?;
    let program = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(raw)
        .to_ascii_lowercase();
    let tail: Vec<&str> = argv.iter().skip(1).map(String::as_str).collect();
    match program.as_str() {
        "cargo" => cargo_kind(&tail),
        "nextest" => Some(ParserKind::Nextest),
        "pytest" => Some(ParserKind::Pytest),
        "jest" => Some(ParserKind::Jest),
        "vitest" => Some(ParserKind::Vitest),
        "playwright" => Some(ParserKind::Playwright),
        "go" if tail.first().copied() == Some("test") => Some(ParserKind::GoTest),
        "python" | "python3" => {
            if tail.first().copied() == Some("-m") && tail.get(1).copied() == Some("pytest") {
                Some(ParserKind::Pytest)
            } else {
                None
            }
        }
        pm if is_package_manager(pm) => package_manager_kind(&tail),
        _ => None,
    }
}

fn cargo_kind(tail: &[&str]) -> Option<ParserKind> {
    match tail.first().copied() {
        Some("test") => Some(ParserKind::CargoTest),
        Some("nextest") => Some(ParserKind::Nextest),
        Some("build" | "check" | "clippy") => Some(ParserKind::CargoBuild),
        _ => None,
    }
}

fn package_manager_kind(tail: &[&str]) -> Option<ParserKind> {
    let token = first_tool_token(tail)?;
    match token {
        "jest" => Some(ParserKind::Jest),
        "vitest" => Some(ParserKind::Vitest),
        "playwright" => Some(ParserKind::Playwright),
        "pytest" => Some(ParserKind::Pytest),
        _ => None,
    }
}

fn first_tool_token<'a>(tail: &'a [&str]) -> Option<&'a str> {
    let mut skip_next = false;
    for tok in tail {
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(
            *tok,
            "run" | "exec" | "dlx" | "x" | "-s" | "--silent" | "pkg"
        ) {
            continue;
        }
        if *tok == "-c" || *tok == "--call" {
            skip_next = true;
            continue;
        }
        if tok.starts_with('-') {
            continue;
        }
        return Some(*tok);
    }
    None
}

fn is_package_manager(program: &str) -> bool {
    matches!(program, "npm" | "pnpm" | "yarn" | "bun" | "npx" | "bunx")
}
