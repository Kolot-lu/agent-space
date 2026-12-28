//! `kas backup list|restore` — offline backup helpers (no running daemon).

use crate::config::default_data_dir;
use kas_store::SqliteBackupStore;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use time::OffsetDateTime;

/// CLI arguments for backup subcommands.
#[derive(Debug, Clone)]
pub struct BackupCliArgs {
    /// Data directory containing `backups/`.
    pub data_dir: Option<PathBuf>,
}

/// Runs `kas backup list`.
pub fn run_backup_list(args: BackupCliArgs) -> ExitCode {
    let mut out = io::stdout();
    let mut err = io::stderr();
    match list_io(args, &mut out, &mut err) {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => ExitCode::from(code),
    }
}

/// Runs `kas backup restore <name>`.
pub fn run_backup_restore(args: BackupCliArgs, name: &str) -> ExitCode {
    let mut out = io::stdout();
    let mut err = io::stderr();
    match restore_io(args, name, &mut out, &mut err) {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => ExitCode::from(code),
    }
}

fn list_io(args: BackupCliArgs, out: &mut dyn Write, err: &mut dyn Write) -> Result<(), u8> {
    let data_dir = resolve_data_dir(args.data_dir, err)?;
    let store = SqliteBackupStore::offline(data_dir);
    let items = store.list().map_err(|e| {
        let _ = writeln!(err, "error: {e}");
        2u8
    })?;
    if items.is_empty() {
        let _ = writeln!(out, "No backups.");
        return Ok(());
    }
    for item in items {
        let local = format_local(item.created_at);
        let marker = if item.compatible { "" } else { " incompatible" };
        let _ = writeln!(
            out,
            "{}  {}  {}  {} bytes  schema {}{marker}",
            item.name,
            item.reason.as_str(),
            local,
            item.size_bytes,
            item.schema_version
        );
    }
    Ok(())
}

fn restore_io(
    args: BackupCliArgs,
    name: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), u8> {
    let data_dir = resolve_data_dir(args.data_dir, err)?;
    let store = SqliteBackupStore::offline(data_dir);
    store.stage_restore(name).map_err(|e| {
        let _ = writeln!(err, "error: {e}");
        2u8
    })?;
    let _ = writeln!(out, "Restart Kolot Agent Space to apply.");
    Ok(())
}

fn resolve_data_dir(explicit: Option<PathBuf>, err: &mut dyn Write) -> Result<PathBuf, u8> {
    match explicit {
        Some(path) => Ok(path),
        None => default_data_dir().map_err(|e| {
            let _ = writeln!(err, "error: {e}");
            2u8
        }),
    }
}

fn format_local(unix_secs: i64) -> String {
    OffsetDateTime::from_unix_timestamp(unix_secs).map_or_else(
        |_| unix_secs.to_string(),
        |dt| {
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
                dt.year(),
                u8::from(dt.month()),
                dt.day(),
                dt.hour(),
                dt.minute(),
                dt.second()
            )
        },
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{BackupCliArgs, list_io, restore_io};
    use kas_app::BackupReason;
    use kas_store::{SCHEMA_VERSION, format_backup_name};
    use std::time::SystemTime;

    #[test]
    fn list_and_restore_on_temp_data_dir() {
        let dir = tempfile::tempdir().expect("temp");
        let data = dir.path().to_path_buf();
        std::fs::create_dir_all(data.join("backups")).expect("backups");
        // Seed a tiny fake backup file with a valid name.
        let name = format_backup_name(SystemTime::now(), BackupReason::Manual, SCHEMA_VERSION);
        std::fs::write(data.join("backups").join(&name), b"sqlite").expect("write");
        let mut out = Vec::new();
        let mut err = Vec::new();
        list_io(
            BackupCliArgs {
                data_dir: Some(data.clone()),
            },
            &mut out,
            &mut err,
        )
        .expect("list");
        let listed = String::from_utf8(out).expect("utf8");
        assert!(listed.contains(&name), "{listed}");
        let mut out = Vec::new();
        let mut err = Vec::new();
        restore_io(
            BackupCliArgs {
                data_dir: Some(data.clone()),
            },
            &name,
            &mut out,
            &mut err,
        )
        .expect("restore");
        assert!(data.join("restore-pending.db").is_file());
        assert!(
            String::from_utf8(out)
                .expect("utf8")
                .contains("Restart Kolot Agent Space")
        );
    }
}
