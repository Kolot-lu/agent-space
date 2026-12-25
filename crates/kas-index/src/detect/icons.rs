//! Logo and icon files that could become the project icon. Names and sizes only.

use super::walk::{FileHit, Scan, rel_slash};
use kas_domain::{IconFormat, IconFound};
use std::cmp::Reverse;

/// At most this many candidates are kept, best first.
const MAX_ICONS: usize = 10;
/// Folders whose images are test data or samples, never the project's own logo.
/// Also tool output (coverage reports, storybook builds) that ships the tool's own favicon.
const SKIP_PARTS: &[&str] = &[
    "test",
    "tests",
    "__tests__",
    "__mocks__",
    "__snapshots__",
    "e2e",
    "fixtures",
    "fixture",
    "examples",
    "example",
    "samples",
    "docs",
    "coverage",
    "lcov-report",
    ".nyc_output",
    "storybook-static",
    "out",
    ".next",
    "tmp",
];
/// Folders where projects usually keep their brand images.
const BRAND_PARTS: &[&str] = &[
    "public",
    "assets",
    "static",
    "resources",
    "icons",
    "images",
    "img",
    "branding",
    "brand",
    "logo",
    "media",
];

/// Lists logo/icon candidates: usable formats first, then by name score, then larger files.
pub(crate) fn detect_icons(scan: &Scan) -> Vec<IconFound> {
    let mut ranked: Vec<(bool, u8, u64, IconFound)> = scan
        .files
        .iter()
        .filter_map(|file| {
            let format = IconFormat::from_file_name(&file.name)?;
            let score = icon_score(file)?;
            Some((
                format.usable(),
                score,
                file.size,
                IconFound {
                    path: file.rel.clone(),
                    format,
                    size: file.size,
                    score,
                },
            ))
        })
        .collect();
    ranked.sort_by(|left, right| {
        (
            Reverse(left.0),
            Reverse(left.1),
            Reverse(left.2),
            &left.3.path,
        )
            .cmp(&(
                Reverse(right.0),
                Reverse(right.1),
                Reverse(right.2),
                &right.3.path,
            ))
    });
    ranked
        .into_iter()
        .take(MAX_ICONS)
        .map(|(_, _, _, icon)| icon)
        .collect()
}

/// Name score 1–100, or `None` when the file does not look like the project's icon.
fn icon_score(file: &FileHit) -> Option<u8> {
    let rel = rel_slash(&file.rel).to_ascii_lowercase();
    let parts: Vec<&str> = rel.split('/').collect();
    let folders = &parts[..parts.len().saturating_sub(1)];
    if folders.iter().any(|part| SKIP_PARTS.contains(part)) {
        return None;
    }
    let name = file.name.to_ascii_lowercase();
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    let in_app_icon_set = folders.iter().any(|part| part.ends_with(".appiconset"));
    let base = if stem == "logo" || stem.starts_with("logo-") || stem.starts_with("logo_") {
        90
    } else if in_app_icon_set {
        85
    } else if matches!(stem, "icon" | "app-icon" | "app_icon" | "appicon") {
        80
    } else if stem.starts_with("apple-touch-icon") {
        75
    } else if stem.starts_with("ic_launcher") {
        70
    } else if stem.starts_with("favicon") {
        60
    } else if stem.contains("logo") {
        50
    } else {
        return None;
    };
    let brand = folders.iter().any(|part| BRAND_PARTS.contains(part));
    Some(if brand { base + 5 } else { base })
}
