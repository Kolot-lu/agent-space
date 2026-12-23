//! Which file-layout flow an update follows.

use std::path::Path;

/// The OS family whose swap and restart rules apply.
///
/// Passed as a parameter (not `cfg!`) so both flows compile and run in tests on any host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// macOS and Linux: a running binary may be replaced by rename.
    Unix,
    /// Windows: a running `.exe` can be renamed but not overwritten.
    Windows,
}

impl Os {
    /// The OS this binary runs on.
    #[must_use]
    pub fn host() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Unix
        }
    }

    /// The OS a target triple (`x86_64-pc-windows-msvc`, …) is built for.
    #[must_use]
    pub fn from_triple(triple: &str) -> Self {
        if triple.contains("windows") {
            Self::Windows
        } else {
            Self::Unix
        }
    }

    /// Name of the binary inside a release archive.
    #[must_use]
    pub fn exe_name(self) -> &'static str {
        match self {
            Self::Unix => "kas",
            Self::Windows => "kas.exe",
        }
    }

    /// Release archive extension for this OS.
    #[must_use]
    pub fn archive_ext(self) -> &'static str {
        match self {
            Self::Unix => "tar.gz",
            Self::Windows => "zip",
        }
    }

    /// Suffix of files placed next to the binary (`.exe` on Windows, so they stay runnable).
    pub(super) fn suffix(self) -> &'static str {
        match self {
            Self::Unix => "",
            Self::Windows => ".exe",
        }
    }

    /// Sibling file of `exe` named `<stem><suffix>`.
    pub(super) fn sibling(self, exe: &Path, stem: &str) -> std::path::PathBuf {
        exe.with_file_name(format!("{stem}{}", self.suffix()))
    }
}
