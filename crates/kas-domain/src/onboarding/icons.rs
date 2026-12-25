//! Logo and icon files found in a repository.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Image format of an icon candidate, from its file extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconFormat {
    /// `.png`.
    Png,
    /// `.jpg` / `.jpeg`.
    Jpeg,
    /// `.svg`.
    Svg,
    /// `.ico`.
    Ico,
}

impl IconFormat {
    /// Format for a file name, or `None` for other extensions.
    #[must_use]
    pub fn from_file_name(name: &str) -> Option<Self> {
        let (_, ext) = name.rsplit_once('.')?;
        match ext.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "svg" => Some(Self::Svg),
            "ico" => Some(Self::Ico),
            _ => None,
        }
    }

    /// True when the format can become a project icon (PNG or JPEG).
    #[must_use]
    pub const fn usable(self) -> bool {
        matches!(self, Self::Png | Self::Jpeg)
    }

    /// Lowercase name used in text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Svg => "svg",
            Self::Ico => "ico",
        }
    }
}

/// A logo or icon file that could become the project icon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IconFound {
    /// Path relative to the repository root.
    pub path: PathBuf,
    /// Image format from the extension.
    pub format: IconFormat,
    /// File size in bytes.
    pub size: u64,
    /// Detector score 1–100: how likely this is the project's own logo (higher is better).
    #[serde(default)]
    pub score: u8,
}

impl IconFound {
    /// True when this file can be used as the project icon.
    #[must_use]
    pub const fn usable(&self) -> bool {
        self.format.usable()
    }
}

#[cfg(test)]
mod tests {
    use super::IconFormat;

    #[test]
    fn formats_come_from_the_extension() {
        assert_eq!(
            IconFormat::from_file_name("logo.PNG"),
            Some(IconFormat::Png)
        );
        assert_eq!(IconFormat::from_file_name("a.jpeg"), Some(IconFormat::Jpeg));
        assert_eq!(IconFormat::from_file_name("a.jpg"), Some(IconFormat::Jpeg));
        assert_eq!(IconFormat::from_file_name("a.svg"), Some(IconFormat::Svg));
        assert_eq!(
            IconFormat::from_file_name("favicon.ico"),
            Some(IconFormat::Ico)
        );
        assert_eq!(IconFormat::from_file_name("logo.gif"), None);
        assert_eq!(IconFormat::from_file_name("logo"), None);
        assert!(IconFormat::Png.usable() && IconFormat::Jpeg.usable());
        assert!(!IconFormat::Svg.usable() && !IconFormat::Ico.usable());
    }
}
