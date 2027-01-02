//! `kas update` without a running daemon: check, download and swap on this host.

use super::{EXIT_UPDATED, Io};
use crate::archive_deps::offline_data_service;
use crate::update::{
    DataDirLock, ExeInstaller, HttpReleaseFeed, JsonStateFile, RestartRequest, UpdateOptions,
};
use kas_app::{
    AppError, RECORD_FORMAT, RecordPhase, ReleaseFeed, StagedUpdate, UpdateInstaller, UpdateRecord,
    UpdateStateFile,
};
use kas_server::ShutdownHandle;
use std::path::Path;
use std::sync::Arc;

pub(super) async fn run(
    options: &UpdateOptions,
    data_dir: &Path,
    check: bool,
    io: &mut Io<'_>,
) -> u8 {
    let Some(base) = &options.feed_base else {
        return io.fail(
            options
                .refusal
                .map_or("no release feed is configured", |(_, reason)| reason),
        );
    };
    let exe = options.exe_path();
    let feed = match HttpReleaseFeed::new(
        base,
        options.keys.clone(),
        &options.triple,
        exe.clone(),
        data_dir.to_path_buf(),
    ) {
        Ok(feed) => feed,
        Err(error) => return io.fail(&error.to_string()),
    };
    let candidate = match feed.latest_after(&options.version).await {
        Ok(Some(candidate)) => candidate,
        Ok(None) => return io.up_to_date(&options.version),
        Err(AppError::Validation(reason)) => {
            return io.fail(&format!("release signature check failed: {reason}"));
        }
        Err(error) => return io.fail(&error.to_string()),
    };
    io.announce(&options.version, &candidate.version);
    if check {
        return EXIT_UPDATED;
    }
    let installer = ExeInstaller::new(
        options,
        exe,
        data_dir.to_path_buf(),
        ShutdownHandle::new(),
        Arc::new(RestartRequest::default()),
    );
    if let Err(refusal) = installer.can_install() {
        return io.fail(&refusal.reason);
    }
    if !io.confirmed(&candidate.version) {
        io.say("Aborted.");
        return super::EXIT_ERROR;
    }
    // No daemon answered, so one that still owns the directory would be updated under its feet.
    let _lock = match DataDirLock::acquire(data_dir) {
        Ok(Some(lock)) => lock,
        Ok(None) => {
            return io.fail(
                "another kas daemon holds the data directory but did not answer; \
                 pass its --bind/--token, or stop it first",
            );
        }
        Err(error) => return io.fail(&format!("lock the data directory: {error}")),
    };
    io.say("downloading...");
    let staged = match feed.download(&candidate, Arc::new(|_, _| {})).await {
        Ok(staged) => staged,
        Err(error) => return io.fail(&error.to_string()),
    };
    if let Err(error) = record_before_swap(options, data_dir, &staged).await {
        return io.fail(&format!("could not back up before updating: {error}"));
    }
    let state = JsonStateFile::new(data_dir);
    if let Err(error) = installer.swap(&staged).await {
        let _ = state.clear().await;
        return io.fail(&error.to_string());
    }
    io.say(&format!("updated to {}", candidate.version));
    EXIT_UPDATED
}

/// The `before-update` backup and the `applying` record, as the daemon writes them; the next
/// `kas serve` then watches the new binary and rolls back if it fails to start.
async fn record_before_swap(
    options: &UpdateOptions,
    data_dir: &Path,
    staged: &StagedUpdate,
) -> Result<(), String> {
    // A host that never ran a daemon has no database: there is nothing to back up or to restore.
    let backup = if data_dir.join("kas.db").is_file() {
        let data = offline_data_service(data_dir).map_err(|error| error.to_string())?;
        data.create_before_update()
            .await
            .map_err(|error| error.to_string())?
            .name
    } else {
        String::new()
    };
    let started_at = time::OffsetDateTime::now_utc().unix_timestamp();
    let record = UpdateRecord {
        format: RECORD_FORMAT,
        from: options.version.clone(),
        to: staged.version.clone(),
        phase: RecordPhase::Applying,
        attempts: 0,
        backup,
        resume: Vec::new(),
        started_at,
        reason: None,
    };
    JsonStateFile::new(data_dir)
        .save(&record)
        .await
        .map_err(|error| error.to_string())
}
