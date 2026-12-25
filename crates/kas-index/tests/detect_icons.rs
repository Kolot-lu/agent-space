//! Logo and icon detection over a fixture folder.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_index::{IconFormat, detect_repo};
use std::path::PathBuf;

fn icons_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/detect/icons")
}

fn paths(findings: &kas_index::RepoFindings) -> Vec<String> {
    findings
        .icons
        .iter()
        .map(|icon| icon.path.to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn usable_logo_comes_first_and_unusable_formats_are_listed_last() {
    let findings = detect_repo(&icons_fixture()).expect("detect");
    assert_eq!(
        paths(&findings),
        [
            "assets/brand/logo.png",
            "App/Assets.xcassets/AppIcon.appiconset/icon-1024.png",
            "App/Assets.xcassets/AppIcon.appiconset/icon-16.png",
            "public/favicon.png",
            "assets/brand/logo.svg",
            "public/favicon.ico",
        ]
    );
    let first = &findings.icons[0];
    assert_eq!(first.format, IconFormat::Png);
    assert!(first.usable());
    assert!(first.size > 0);
    assert!(!findings.icons[4].usable());
    assert!(!findings.icons[5].usable());
}

#[test]
fn test_docs_and_unrelated_images_are_ignored() {
    let found = paths(&detect_repo(&icons_fixture()).expect("detect"));
    assert!(!found.iter().any(|path| path.starts_with("tests/")));
    assert!(!found.iter().any(|path| path.starts_with("docs/")));
    assert!(!found.contains(&"src/main.png".to_owned()));
}
