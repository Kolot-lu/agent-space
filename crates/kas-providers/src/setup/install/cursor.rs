//! Cursor Agent CLI install plan (default channel only; never `grok`).

use super::platform::HostPlatform;
use kas_app::{
    AppError, AppResult, Artifact, ArtifactFetcher, InstallPlan, Unpack, Verify, validate_version,
};
use kas_domain::ProviderId;
use std::path::PathBuf;

const INSTALL_SCRIPT: &str = "https://cursor.com/install";
/// The launcher script inside the unpacked archive.
const ENTRY: &str = "dist-package/cursor-agent";
const CURSOR_DOWNLOAD_HOST: &str = "https://downloads.cursor.com/";

/// Builds the latest Cursor Agent install plan for `platform`.
pub(super) async fn plan_latest(
    fetcher: &dyn ArtifactFetcher,
    platform: HostPlatform,
) -> AppResult<InstallPlan> {
    let script = fetcher.get_text(INSTALL_SCRIPT).await?;
    let (version, url) = extract_cursor_agent_url(&script, platform)?;
    validate_version(&version)?;
    ensure_cursor_download_host(&url)?;
    let plan = InstallPlan {
        provider: ProviderId::new("cursor").map_err(AppError::Domain)?,
        version,
        artifacts: vec![Artifact {
            url,
            size: None,
            verify: Verify::HttpsOnly,
            unpack: Unpack::TarGz,
            dest: PathBuf::from("cursor-agent"),
        }],
        // The archive has one top folder (Cursor's own installer strips it); the script
        // stays next to its `node` inside it.
        entry: PathBuf::from(ENTRY),
    };
    plan.validate()?;
    Ok(plan)
}

fn ensure_cursor_download_host(url: &str) -> AppResult<()> {
    if url.starts_with(CURSOR_DOWNLOAD_HOST) {
        Ok(())
    } else {
        Err(AppError::Provider(format!(
            "refusing Cursor download URL outside downloads.cursor.com: {url}"
        )))
    }
}

/// Extracts the lab version id and concrete download URL from the Cursor install script.
///
/// The script embeds a template URL with `${OS}` / `${ARCH}`; this function never executes it.
///
/// # Errors
/// Returns when the expected `downloads.cursor.com/lab/<id>/…` pattern is missing.
pub fn extract_cursor_agent_url(
    script: &str,
    platform: HostPlatform,
) -> AppResult<(String, String)> {
    let marker = "downloads.cursor.com/lab/";
    let start = script
        .find(marker)
        .ok_or_else(|| AppError::Provider("Cursor install script missing lab URL".into()))?;
    let rest = &script[start + marker.len()..];
    let version = rest
        .split(|ch: char| ch == '/' || ch == '"' || ch == '\'' || ch.is_whitespace())
        .next()
        .filter(|part| !part.is_empty())
        .ok_or_else(|| AppError::Provider("Cursor install script missing lab version id".into()))?
        .to_owned();
    if version.eq_ignore_ascii_case("grok") {
        return Err(AppError::Provider("refusing Cursor grok channel".into()));
    }
    validate_version(&version)?;
    let url = format!(
        "https://downloads.cursor.com/lab/{version}/{}/{}/agent-cli-package.tar.gz",
        platform.os, platform.arch
    );
    ensure_cursor_download_host(&url)?;
    Ok((version, url))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{ensure_cursor_download_host, extract_cursor_agent_url};
    use crate::setup::install::platform::platform_for;

    const FIXTURE: &str = r#"#!/bin/bash
OS="$(uname -s)"
case "$OS" in
    Linux*)     OS="linux";;
    Darwin*)    OS="darwin";;
esac
ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64)  ARCH="x64";;
    arm64|aarch64) ARCH="arm64";;
esac
DOWNLOAD_URL="https://downloads.cursor.com/lab/2026.12.10-bbb5732/${OS}/${ARCH}/agent-cli-package.tar.gz"
"#;

    #[test]
    fn extracts_url_from_install_script_fixture() {
        let platform = platform_for("macos", "aarch64");
        let (version, url) = extract_cursor_agent_url(FIXTURE, platform).expect("url");
        assert_eq!(version, "2026.12.10-bbb5732");
        assert_eq!(
            url,
            "https://downloads.cursor.com/lab/2026.12.10-bbb5732/darwin/arm64/agent-cli-package.tar.gz"
        );
        ensure_cursor_download_host(&url).expect("pinned host");
    }

    /// The archive has one top folder, which Cursor's own installer strips; KAS keeps it, so the
    /// launcher script is found at `dist-package/cursor-agent`, next to its `node`.
    #[tokio::test]
    async fn the_entry_is_the_script_in_the_archive_top_folder() {
        use super::plan_latest;
        use kas_app::testing::FakeArtifactFetcher;
        let fetcher = FakeArtifactFetcher::new();
        fetcher.set_text("https://cursor.com/install", FIXTURE);
        let plan = plan_latest(&fetcher, platform_for("macos", "aarch64"))
            .await
            .expect("plan");
        assert_eq!(
            plan.entry,
            std::path::PathBuf::from("dist-package/cursor-agent")
        );
        assert_eq!(plan.artifacts.len(), 1);
    }

    #[test]
    fn rejects_non_cursor_download_host() {
        let err = ensure_cursor_download_host("https://evil.example/lab/x/agent.tar.gz")
            .expect_err("foreign");
        assert!(err.to_string().contains("downloads.cursor.com"));
    }

    #[test]
    fn rejects_traversal_lab_id() {
        let script = r#"DOWNLOAD_URL="https://downloads.cursor.com/lab/../evil/linux/x64/agent-cli-package.tar.gz""#;
        let err =
            extract_cursor_agent_url(script, platform_for("linux", "x86_64")).expect_err("..");
        assert!(err.to_string().contains("version") || err.to_string().contains("allowed"));
    }
}
