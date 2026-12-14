//! Host OS / architecture labels shared by Claude and Cursor install planners.

/// Target triple fragment used in download URLs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostPlatform {
    /// `darwin`, `linux`, or `win32`.
    pub os: &'static str,
    /// `arm64` or `x64`.
    pub arch: &'static str,
    /// Claude native platform directory (`darwin-arm64`, `linux-x64`, …).
    pub claude_dir: &'static str,
    /// GitHub asset fragment for the ACP adapter zip.
    pub acp_asset: &'static str,
}

/// Detects the current host platform.
#[must_use]
pub fn host_platform() -> HostPlatform {
    platform_for(std::env::consts::OS, std::env::consts::ARCH)
}

/// Maps `(os, arch)` consts into download labels. Used by tests.
#[must_use]
pub(crate) fn platform_for(os: &str, arch: &str) -> HostPlatform {
    let arch = match arch {
        "aarch64" | "arm64" => "arm64",
        "x86_64" | "amd64" => "x64",
        other => other,
    };
    match (os, arch) {
        ("macos", "arm64") => HostPlatform {
            os: "darwin",
            arch: "arm64",
            claude_dir: "darwin-arm64",
            acp_asset: "darwin-arm64",
        },
        ("macos", "x64") => HostPlatform {
            os: "darwin",
            arch: "x64",
            claude_dir: "darwin-x64",
            acp_asset: "darwin-x64",
        },
        ("linux", "arm64") => HostPlatform {
            os: "linux",
            arch: "arm64",
            claude_dir: "linux-arm64",
            acp_asset: "linux-arm64",
        },
        ("windows", "arm64") => HostPlatform {
            os: "win32",
            arch: "arm64",
            claude_dir: "win32-arm64",
            acp_asset: "windows-arm64",
        },
        ("windows", "x64") => HostPlatform {
            os: "win32",
            arch: "x64",
            claude_dir: "win32-x64",
            acp_asset: "windows-x64",
        },
        // linux/x64 and any unrecognised host fall back to the linux-x64 labels.
        _ => HostPlatform {
            os: "linux",
            arch: "x64",
            claude_dir: "linux-x64",
            acp_asset: "linux-x64",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::platform_for;

    #[test]
    fn mapping_table() {
        let mac = platform_for("macos", "aarch64");
        assert_eq!(mac.os, "darwin");
        assert_eq!(mac.arch, "arm64");
        assert_eq!(mac.claude_dir, "darwin-arm64");
        let win = platform_for("windows", "x86_64");
        assert_eq!(win.os, "win32");
        assert_eq!(win.arch, "x64");
        assert_eq!(win.claude_dir, "win32-x64");
    }
}
