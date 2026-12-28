//! `kas devices`: list the computers paired with the running daemon and revoke one.

use super::panic_cmd::{resolve_data_dir, resolve_token};
use super::ui_client::request_once;
use crate::config::default_bind_addr;
use kas_protocol::{Command, CommandOutput, DevicePermission, PairedClientDto, UnixMillis};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const EXIT_NO_MATCH: u8 = 1;
const EXIT_FAILED: u8 = 2;
/// Key characters shown in the list.
const SHORT_KEY: usize = 12;
/// Fewer key characters than this never select a device.
const MIN_PREFIX: usize = 6;

/// What `kas devices` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DevicesAction {
    /// Print every paired computer.
    List,
    /// Revoke the one computer with this name or key prefix.
    Revoke(String),
}

/// CLI arguments for [`run_devices`].
#[derive(Debug, Clone)]
pub struct DevicesCliArgs {
    /// Daemon bind address (`ws://{bind}/ui`).
    pub bind: SocketAddr,
    /// Explicit UI token (`--token` or env `KAS_UI_TOKEN`).
    pub token: Option<String>,
    /// Data directory that may contain `ui.token`.
    pub data_dir: Option<PathBuf>,
    /// List or revoke.
    pub action: DevicesAction,
}

impl Default for DevicesCliArgs {
    fn default() -> Self {
        Self {
            bind: default_bind_addr(),
            token: None,
            data_dir: None,
            action: DevicesAction::List,
        }
    }
}

/// Runs `kas devices` on the real streams.
pub async fn run_devices(args: DevicesCliArgs) -> ExitCode {
    let mut out = io::stdout();
    let mut err = io::stderr();
    ExitCode::from(run_devices_io(args, &mut out, &mut err).await)
}

/// Testable entry: exit 0 done, 1 no single computer matches, 2 failed.
pub async fn run_devices_io(args: DevicesCliArgs, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    match run(args, out, err).await {
        Ok(code) => code,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            EXIT_FAILED
        }
    }
}

async fn run(args: DevicesCliArgs, out: &mut dyn Write, err: &mut dyn Write) -> Result<u8, String> {
    let data_dir = resolve_data_dir(args.data_dir)?;
    let token = resolve_token(args.token, None, &data_dir)?;
    let clients = match request_once(args.bind, &token, Command::ListPairedClients)
        .await
        .map_err(|e| e.to_string())?
    {
        CommandOutput::PairedClients { clients } => clients,
        other => return Err(format!("unexpected response: {other:?}")),
    };
    let query = match args.action {
        DevicesAction::List => {
            for line in table(&clients) {
                let _ = writeln!(out, "{line}");
            }
            return Ok(0);
        }
        DevicesAction::Revoke(query) => query,
    };
    match find(&clients, &query) {
        Found::One(client) => {
            let command = Command::RevokeClient {
                key: client.key.clone(),
            };
            match request_once(args.bind, &token, command)
                .await
                .map_err(|e| e.to_string())?
            {
                CommandOutput::Done => {}
                other => return Err(format!("unexpected response: {other:?}")),
            }
            let _ = writeln!(
                out,
                "Revoked {}. It cannot connect again without a new pairing code.",
                label(client)
            );
            Ok(0)
        }
        Found::Revoked(client) => {
            let _ = writeln!(out, "{} is already revoked.", label(client));
            Ok(0)
        }
        Found::Several(matches) => {
            let _ = writeln!(
                err,
                "error: \"{query}\" matches more than one computer; nothing was revoked. \
Use the key of the one you mean:"
            );
            candidates(&matches, err);
            Ok(EXIT_NO_MATCH)
        }
        Found::Nothing(active) => {
            let _ = writeln!(
                err,
                "error: no paired computer matches \"{query}\"; nothing was revoked. \
Give its full name or at least {MIN_PREFIX} characters of its key."
            );
            candidates(&active, err);
            Ok(EXIT_NO_MATCH)
        }
    }
}

enum Found<'a> {
    One(&'a PairedClientDto),
    /// Only an already revoked computer matches.
    Revoked(&'a PairedClientDto),
    Several(Vec<&'a PairedClientDto>),
    /// No match; holds the computers that could be revoked.
    Nothing(Vec<&'a PairedClientDto>),
}

fn find<'a>(clients: &'a [PairedClientDto], query: &str) -> Found<'a> {
    let matches = |client: &&PairedClientDto| {
        client.name == query || (query.len() >= MIN_PREFIX && client.key.starts_with(query))
    };
    let (active, revoked): (Vec<_>, Vec<_>) = clients
        .iter()
        .partition(|client| client.revoked_at.is_none());
    let hits: Vec<_> = active.iter().copied().filter(matches).collect();
    match hits.as_slice() {
        [one] => Found::One(one),
        [] => revoked
            .into_iter()
            .find(matches)
            .map_or(Found::Nothing(active), Found::Revoked),
        _ => Found::Several(hits),
    }
}

/// The name comes from the other computer: control characters never reach the terminal.
fn printable(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

fn short_key(client: &PairedClientDto) -> String {
    client.key.chars().take(SHORT_KEY).collect()
}

fn label(client: &PairedClientDto) -> String {
    format!("{} (key {})", printable(&client.name), short_key(client))
}

fn candidates(clients: &[&PairedClientDto], err: &mut dyn Write) {
    for client in clients {
        let _ = writeln!(err, "  {}  {}", short_key(client), printable(&client.name));
    }
}

fn table(clients: &[PairedClientDto]) -> Vec<String> {
    if clients.is_empty() {
        return vec!["No paired computers.".to_owned()];
    }
    let head = ["NAME", "PERMISSION", "STATE", "KEY", "PAIRED", "LAST SEEN"].map(str::to_owned);
    let rows: Vec<[String; 6]> = std::iter::once(head)
        .chain(clients.iter().map(row))
        .collect();
    let mut widths = [0; 6];
    for row in &rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    rows.iter()
        .map(|row| {
            let cells: Vec<String> = row
                .iter()
                .zip(widths)
                .map(|(cell, width)| format!("{cell:<width$}"))
                .collect();
            cells.join("  ").trim_end().to_owned()
        })
        .collect()
}

fn row(client: &PairedClientDto) -> [String; 6] {
    let permission = match client.permission {
        DevicePermission::Full => "full",
        DevicePermission::ViewOnly => "view only",
    };
    let state = if client.revoked_at.is_some() {
        "revoked"
    } else {
        "active"
    };
    [
        printable(&client.name),
        permission.to_owned(),
        state.to_owned(),
        short_key(client),
        time_of(client.created_at),
        client.last_seen.map_or_else(|| "never".to_owned(), time_of),
    ]
}

/// UTC to the second, such as `2026-01-02T10:00:00Z`.
fn time_of(at: UnixMillis) -> String {
    OffsetDateTime::from_unix_timestamp(at.0 / 1000)
        .ok()
        .and_then(|at| at.format(&Rfc3339).ok())
        .unwrap_or_else(|| "unknown".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(name: &str, key: &str, revoked: bool) -> PairedClientDto {
        PairedClientDto {
            key: key.to_owned(),
            name: name.to_owned(),
            permission: DevicePermission::Full,
            created_at: UnixMillis(0),
            last_seen: None,
            revoked_at: revoked.then_some(UnixMillis(1)),
        }
    }

    fn fleet() -> Vec<PairedClientDto> {
        vec![
            client("laptop", "AAAAAAAA1111=", false),
            client("twin", "BBBBBBBB1111=", false),
            client("twin", "BBBBBBBB2222=", false),
            client("sold", "CCCCCCCC1111=", true),
        ]
    }

    fn one(query: &str) -> Option<String> {
        match find(&fleet(), query) {
            Found::One(client) => Some(client.key.clone()),
            _ => None,
        }
    }

    #[test]
    fn a_name_or_a_key_prefix_selects_one_computer() {
        assert_eq!(one("laptop").as_deref(), Some("AAAAAAAA1111="));
        assert_eq!(one("AAAAAA").as_deref(), Some("AAAAAAAA1111="));
        assert_eq!(one("BBBBBBBB2").as_deref(), Some("BBBBBBBB2222="));
    }

    #[test]
    fn a_shared_name_or_prefix_is_ambiguous() {
        for query in ["twin", "BBBBBBBB"] {
            assert!(
                matches!(find(&fleet(), query), Found::Several(hits) if hits.len() == 2),
                "{query}"
            );
        }
    }

    #[test]
    fn unknown_short_and_partial_queries_select_nothing() {
        for query in ["phone", "lap", "Laptop", "AAAAA", ""] {
            assert!(
                matches!(find(&fleet(), query), Found::Nothing(active) if active.len() == 3),
                "{query}"
            );
        }
    }

    #[test]
    fn a_revoked_computer_is_reported_unless_an_active_one_has_its_name() {
        assert!(matches!(find(&fleet(), "sold"), Found::Revoked(_)));
        let mut again = fleet();
        again.push(client("sold", "DDDDDDDD1111=", false));
        assert!(matches!(find(&again, "sold"), Found::One(c) if c.key.starts_with('D')));
    }

    #[test]
    fn the_table_shows_state_and_hides_control_characters() {
        let lines = table(&[client("a\u{1b}[2J", "AAAAAAAAAAAAAAAAAAAA=", true)]);
        assert!(lines[0].starts_with("NAME"), "{lines:?}");
        assert!(lines[1].contains("a?[2J"), "{lines:?}");
        assert!(lines[1].contains("revoked"), "{lines:?}");
        assert!(lines[1].contains("AAAAAAAAAAAA "), "{lines:?}");
        assert!(!lines[1].contains("AAAAAAAAAAAAA"), "{lines:?}");
        assert!(
            lines[1].contains("1970-01-01T00:00:00Z  never"),
            "{lines:?}"
        );
        assert_eq!(table(&[]), ["No paired computers."]);
    }
}
