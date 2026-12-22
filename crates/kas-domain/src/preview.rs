//! Preview: kinds of detected servers and the label table.

use serde::{Deserialize, Serialize};

/// What a detected server is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerKind {
    /// A web UI dev server (also Storybook).
    Frontend,
    /// An API or application backend.
    Backend,
    /// A static file server.
    Static,
    /// A database: never offered as a web link and never forwarded.
    Database,
    /// Anything else.
    Other,
}

/// Which interfaces a listening socket accepts connections on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BindScope {
    /// Loopback only (`127.0.0.1`, `::1`).
    Loopback,
    /// Any interface (`0.0.0.0`, `::`, or a network address).
    Any,
}

const DATABASE: &[&str] = &["postgres", "redis-server", "mysqld", "mongod"];
const FRONTEND: &[&str] = &[
    "vite",
    "next dev",
    "webpack-dev-server",
    "astro dev",
    "nuxt dev",
    "parcel",
    "react-scripts start",
    "ng serve",
    "svelte-kit dev",
    "nsh run",
];
const BACKEND: &[&str] = &[
    "uvicorn",
    "gunicorn",
    "flask run",
    "fastapi dev",
    "rails s",
    "cargo run",
    "go run",
    "npm run start:api",
    "node server",
];
const STATIC: &[&str] = &[
    "python -m http.server",
    "python3 -m http.server",
    "serve",
    "http-server",
    "live-server",
];

/// Names a server from its command line and port (the spike's table).
///
/// The command line decides; the port only shapes the fallback label. Matching is case
/// insensitive: a pattern with a space must occur in the space-joined arguments, a single word
/// must equal one argument (path and `.exe` stripped).
#[must_use]
pub fn label(cmdline: &[String], port: u16) -> (ServerKind, String) {
    let tokens: Vec<String> = cmdline.iter().map(|arg| normalise_arg(arg)).collect();
    let joined = tokens.join(" ");
    if matches_any(DATABASE, &tokens, &joined) {
        return (ServerKind::Database, "database".to_owned());
    }
    if tokens.iter().any(|token| token.contains("storybook")) {
        return (ServerKind::Frontend, "Storybook".to_owned());
    }
    if matches_any(FRONTEND, &tokens, &joined) {
        return (ServerKind::Frontend, "frontend dev server".to_owned());
    }
    if matches_any(STATIC, &tokens, &joined) {
        return (ServerKind::Static, "static file server".to_owned());
    }
    if matches_any(BACKEND, &tokens, &joined) {
        return (ServerKind::Backend, "backend API".to_owned());
    }
    let exe = tokens.first().map_or("server", String::as_str);
    let exe = if exe.is_empty() { "server" } else { exe };
    (ServerKind::Other, format!("{exe} :{port}"))
}

fn matches_any(patterns: &[&str], tokens: &[String], joined: &str) -> bool {
    patterns.iter().any(|pattern| {
        if pattern.contains(' ') {
            joined.contains(pattern)
        } else {
            tokens.iter().any(|token| token == pattern)
        }
    })
}

/// Lowercases an argument; a path loses its directories and an `.exe` suffix.
fn normalise_arg(arg: &str) -> String {
    let lower = arg.to_lowercase();
    let base = if lower.contains('/') || lower.contains('\\') {
        lower.rsplit(['/', '\\']).next().unwrap_or(&lower)
    } else {
        lower.as_str()
    };
    base.strip_suffix(".exe").unwrap_or(base).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn label_table_rows() {
        let rows: &[(&[&str], u16, ServerKind, &str)] = &[
            (
                &["node", "/p/node_modules/.bin/vite"],
                5173,
                ServerKind::Frontend,
                "frontend dev server",
            ),
            (
                &["node", "next", "dev"],
                3000,
                ServerKind::Frontend,
                "frontend dev server",
            ),
            (
                &["nsh", "run", "."],
                4000,
                ServerKind::Frontend,
                "frontend dev server",
            ),
            (
                &["node", "start-storybook", "-p", "6006"],
                6006,
                ServerKind::Frontend,
                "Storybook",
            ),
            (
                &["/usr/bin/python3", "-m", "uvicorn", "app:app"],
                8000,
                ServerKind::Backend,
                "backend API",
            ),
            (&["cargo", "run"], 8080, ServerKind::Backend, "backend API"),
            (
                &["node", "server.js"],
                8081,
                ServerKind::Backend,
                "backend API",
            ),
            (
                &["node", "worker.js"],
                8083,
                ServerKind::Other,
                "node :8083",
            ),
            (
                &["node", "server"],
                8082,
                ServerKind::Backend,
                "backend API",
            ),
            (
                &["python3", "-m", "http.server", "8000"],
                8000,
                ServerKind::Static,
                "static file server",
            ),
            (
                &["npx", "serve", "dist"],
                3000,
                ServerKind::Static,
                "static file server",
            ),
            (
                &["/opt/pg/bin/postgres", "-D", "d"],
                5432,
                ServerKind::Database,
                "database",
            ),
            (
                &["redis-server", "*:6379"],
                6379,
                ServerKind::Database,
                "database",
            ),
            (
                &["C:\\tools\\Thing.EXE"],
                9000,
                ServerKind::Other,
                "thing :9000",
            ),
            (&[], 9100, ServerKind::Other, "server :9100"),
        ];
        for (argv, port, kind, text) in rows {
            assert_eq!(
                label(&cmd(argv), *port),
                (*kind, (*text).to_owned()),
                "{argv:?}"
            );
        }
    }

    #[test]
    fn matching_ignores_case() {
        assert_eq!(label(&cmd(&["VITE"]), 1).0, ServerKind::Frontend);
    }
}
