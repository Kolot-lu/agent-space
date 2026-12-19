//! `kas doctor` lines for project storage zones.

use std::path::Path;

/// Storage lines for every project whose zone folder exists.
///
/// Standalone `kas doctor` has no live storage cache, so each line is `not scanned yet`.
/// Never starts a scan and never creates a zone.
pub(crate) async fn storage_lines() -> Vec<String> {
    match crate::config::default_data_dir() {
        Ok(data_dir) => storage_lines_for(&data_dir).await,
        Err(_) => Vec::new(),
    }
}

async fn storage_lines_for(data_dir: &Path) -> Vec<String> {
    let path = data_dir.join("kas.db");
    if !path.is_file() {
        return Vec::new();
    }
    let Ok(store) = kas_store::open(&path) else {
        return Vec::new();
    };
    let Ok(projects) = kas_app::ProjectRepo::list(&store.projects()).await else {
        return Vec::new();
    };
    projects
        .iter()
        .filter(|project| kas_app::resolve_zone(project).is_dir())
        .map(|project| format_storage_line(project.name().as_str(), None))
        .collect()
}

/// Formats one Doctor storage line from a cached report, or `not scanned yet`.
#[must_use]
pub(crate) fn format_storage_line(
    project: &str,
    report: Option<&kas_domain::StorageReport>,
) -> String {
    let Some(report) = report.filter(|report| !report.scanning) else {
        return format!("Storage {project}: not scanned yet");
    };
    format!(
        "Storage {project}: {} (free {}, auto {}, keep {})",
        format_gb(report.total_bytes),
        format_gb(report.free_bytes),
        format_gb(report.auto_bytes),
        format_gb(report.keep_bytes),
    )
}

fn format_gb(bytes: u64) -> String {
    let tenths = bytes.saturating_add(50_000_000) / 100_000_000;
    format!("{}.{} GB", tenths / 10, tenths % 10)
}
