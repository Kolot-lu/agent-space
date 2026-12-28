//! Claude Code native binary + ACP adapter install plan.

use super::gpg;
use super::platform::HostPlatform;
use kas_app::{
    AppError, AppResult, Artifact, ArtifactFetcher, InstallPlan, Unpack, Verify, validate_version,
};
use kas_domain::ProviderId;
use serde_json::Value;
use std::path::PathBuf;

const RELEASES: &str = "https://downloads.claude.ai/claude-code-releases";
const ACP_LATEST: &str =
    "https://api.github.com/repos/agentclientprotocol/claude-agent-acp/releases/latest";
const ACP_DOWNLOAD_PREFIX: &str =
    "https://github.com/agentclientprotocol/claude-agent-acp/releases/download/";

/// Builds the latest Claude install plan for `platform`.
pub(super) async fn plan_latest(
    fetcher: &dyn ArtifactFetcher,
    platform: HostPlatform,
) -> AppResult<InstallPlan> {
    let version = fetcher
        .get_text(&format!("{RELEASES}/stable"))
        .await?
        .trim()
        .to_owned();
    validate_version(&version)?;
    let manifest_url = format!("{RELEASES}/{version}/manifest.json");
    let manifest_text = fetcher.get_text(&manifest_url).await?;
    let signature = fetcher.get_text(&format!("{manifest_url}.sig")).await?;
    gpg::verify_anthropic_manifest(manifest_text.as_bytes(), &signature)?;
    require_manifest_version(&manifest_text, &version)?;
    let (checksum, size) = platform_checksum(&manifest_text, platform.claude_dir)?;
    let native_name = if platform.os == "win32" {
        "claude.exe"
    } else {
        "claude"
    };
    let native = Artifact {
        url: format!("{RELEASES}/{version}/{}/claude", platform.claude_dir),
        size: Some(size),
        verify: Verify::Sha256(checksum),
        unpack: Unpack::Executable,
        dest: PathBuf::from(native_name),
    };
    let adapter = acp_artifact(fetcher, platform).await?;
    let plan = InstallPlan {
        provider: ProviderId::new("claude").map_err(AppError::Domain)?,
        version,
        artifacts: vec![native, adapter],
        entry: PathBuf::from(native_name),
    };
    plan.validate()?;
    Ok(plan)
}

fn require_manifest_version(manifest_text: &str, expected: &str) -> AppResult<()> {
    let manifest: Value = serde_json::from_str(manifest_text)
        .map_err(|source| AppError::Provider(format!("Claude manifest JSON: {source}")))?;
    let actual = manifest
        .get("version")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Provider("Claude manifest missing version".into()))?;
    if actual != expected {
        return Err(AppError::Provider(format!(
            "Claude manifest version `{actual}` does not match requested `{expected}`"
        )));
    }
    Ok(())
}

fn platform_checksum(manifest_text: &str, platform_key: &str) -> AppResult<(String, u64)> {
    let manifest: Value = serde_json::from_str(manifest_text)
        .map_err(|source| AppError::Provider(format!("Claude manifest JSON: {source}")))?;
    let platform = manifest
        .get("platforms")
        .and_then(|platforms| platforms.get(platform_key))
        .ok_or_else(|| {
            AppError::Provider(format!("Claude manifest missing platform `{platform_key}`"))
        })?;
    let checksum = platform
        .get("checksum")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Provider("Claude manifest missing checksum".into()))?
        .to_ascii_lowercase();
    let size = platform
        .get("size")
        .and_then(Value::as_u64)
        .ok_or_else(|| AppError::Provider("Claude manifest missing size".into()))?;
    Ok((checksum, size))
}

/// The latest adapter on its own, versioned by its release.
pub(super) async fn plan_adapter(
    fetcher: &dyn ArtifactFetcher,
    platform: HostPlatform,
) -> AppResult<InstallPlan> {
    let body = fetcher.get_text(ACP_LATEST).await?;
    let adapter = parse_acp_asset(&body, platform)?;
    let release: Value = serde_json::from_str(&body)
        .map_err(|source| AppError::Provider(format!("GitHub release JSON: {source}")))?;
    let version = release
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Provider("GitHub release missing tag_name".into()))?
        .trim_start_matches('v')
        .to_owned();
    let plan = InstallPlan {
        provider: ProviderId::new("claude").map_err(AppError::Domain)?,
        version,
        entry: adapter.dest.clone(),
        artifacts: vec![adapter],
    };
    plan.validate()?;
    Ok(plan)
}

async fn acp_artifact(
    fetcher: &dyn ArtifactFetcher,
    platform: HostPlatform,
) -> AppResult<Artifact> {
    let body = fetcher.get_text(ACP_LATEST).await?;
    parse_acp_asset(&body, platform)
}

/// Parses a GitHub release JSON document into the ACP adapter artifact.
pub(crate) fn parse_acp_asset(body: &str, platform: HostPlatform) -> AppResult<Artifact> {
    let release: Value = serde_json::from_str(body)
        .map_err(|source| AppError::Provider(format!("GitHub release JSON: {source}")))?;
    let assets = release
        .get("assets")
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::Provider("GitHub release missing assets".into()))?;
    let zip_name = format!("claude-agent-acp-{}.zip", platform.acp_asset);
    let tar_name = format!("claude-agent-acp-{}.tar.gz", platform.acp_asset);
    let asset = assets
        .iter()
        .find(|asset| asset.get("name").and_then(Value::as_str) == Some(zip_name.as_str()))
        .or_else(|| {
            assets
                .iter()
                .find(|asset| asset.get("name").and_then(Value::as_str) == Some(tar_name.as_str()))
        })
        .ok_or_else(|| {
            AppError::Provider(format!(
                "GitHub release missing asset for {}",
                platform.acp_asset
            ))
        })?;
    let url = asset
        .get("browser_download_url")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Provider("GitHub asset missing browser_download_url".into()))?
        .to_owned();
    if !url.starts_with(ACP_DOWNLOAD_PREFIX) {
        return Err(AppError::Provider(format!(
            "refusing ACP download URL outside pinned GitHub releases host: {url}"
        )));
    }
    let digest = asset
        .get("digest")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Provider("GitHub asset missing digest".into()))?;
    let checksum = digest
        .strip_prefix("sha256:")
        .ok_or_else(|| AppError::Provider(format!("unexpected digest `{digest}`")))?
        .to_ascii_lowercase();
    let size = asset.get("size").and_then(Value::as_u64);
    let unpack = if std::path::Path::new(&url)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        Unpack::ZipFile
    } else {
        Unpack::TarGzFile
    };
    // The archive also holds a whole `claude`; only the adapter is taken out of it.
    let name = if platform.os == "win32" {
        "claude-agent-acp.exe"
    } else {
        "claude-agent-acp"
    };
    Ok(Artifact {
        url,
        size,
        verify: Verify::Sha256(checksum),
        unpack,
        dest: PathBuf::from(name),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{parse_acp_asset, platform_checksum, require_manifest_version};
    use crate::setup::install::platform::platform_for;
    use kas_app::{Unpack, Verify};

    const PINNED_ACP_URL: &str = "https://github.com/agentclientprotocol/claude-agent-acp/releases/download/v0.1.0/claude-agent-acp-darwin-arm64.zip";

    #[test]
    fn reads_checksum_from_manifest_fixture() {
        let manifest = r#"{
            "version": "1.2.3",
            "platforms": {
                "darwin-arm64": {
                    "binary": "claude",
                    "checksum": "aabbccddeeff00112233445566778899aabbccddeeff00112233445566778899",
                    "size": 42
                }
            }
        }"#;
        let (sum, size) = platform_checksum(manifest, "darwin-arm64").expect("checksum");
        assert_eq!(
            sum,
            "aabbccddeeff00112233445566778899aabbccddeeff00112233445566778899"
        );
        assert_eq!(size, 42);
    }

    #[test]
    fn require_manifest_version_matches() {
        let manifest = r#"{"version":"1.2.3","platforms":{}}"#;
        require_manifest_version(manifest, "1.2.3").expect("match");
        assert!(require_manifest_version(manifest, "9.9.9").is_err());
    }

    #[test]
    fn parses_github_release_fixture() {
        let body = format!(
            r#"{{
            "tag_name": "v0.1.0",
            "assets": [
                {{
                    "name": "claude-agent-acp-darwin-arm64.zip",
                    "browser_download_url": "{PINNED_ACP_URL}",
                    "digest": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                    "size": 10
                }}
            ]
        }}"#
        );
        let artifact = parse_acp_asset(&body, platform_for("macos", "aarch64")).expect("asset");
        assert_eq!(artifact.url, PINNED_ACP_URL);
        assert!(matches!(artifact.verify, Verify::Sha256(_)));
        assert_eq!(artifact.unpack, Unpack::ZipFile);
        assert_eq!(artifact.dest, std::path::Path::new("claude-agent-acp"));
        assert_eq!(artifact.size, Some(10));
    }

    #[test]
    fn rejects_foreign_acp_host() {
        let body = r#"{
            "tag_name": "v0.1.0",
            "assets": [
                {
                    "name": "claude-agent-acp-darwin-arm64.zip",
                    "browser_download_url": "https://evil.example/acp.zip",
                    "digest": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                    "size": 10
                }
            ]
        }"#;
        let err = parse_acp_asset(body, platform_for("macos", "aarch64")).expect_err("foreign");
        assert!(err.to_string().contains("pinned"));
    }
}
