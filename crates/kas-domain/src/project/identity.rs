//! Project description, icon and isolation mode.

use crate::DomainError;
use serde::{Deserialize, Serialize};

/// Maximum character length for a [`ProjectDescription`].
pub const PROJECT_DESCRIPTION_MAX_CHARS: usize = 140;

/// Static reason for [`DomainError::Invalid`] when a description exceeds the max.
/// Digits must match [`PROJECT_DESCRIPTION_MAX_CHARS`] (enforced in tests).
const DESCRIPTION_TOO_LONG_REASON: &str = "too long (max 140 characters)";

/// Trimmed project description: 1..=[`PROJECT_DESCRIPTION_MAX_CHARS`] characters, no control characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDescription(String);

impl ProjectDescription {
    /// Validates and wraps a description string.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when empty after trim, longer than
    /// [`PROJECT_DESCRIPTION_MAX_CHARS`], or containing control characters.
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        let trimmed = value.trim();
        let len = trimmed.chars().count();
        if len == 0 {
            return Err(DomainError::Invalid {
                field: "description",
                reason: "must not be empty",
            });
        }
        if len > PROJECT_DESCRIPTION_MAX_CHARS {
            return Err(DomainError::Invalid {
                field: "description",
                reason: DESCRIPTION_TOO_LONG_REASON,
            });
        }
        if trimmed.chars().any(char::is_control) {
            return Err(DomainError::Invalid {
                field: "description",
                reason: "must not contain control characters",
            });
        }
        if trimmed.len() == value.len() {
            Ok(Self(value))
        } else {
            Ok(Self(trimmed.to_owned()))
        }
    }

    /// Returns the inner string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Palette key for emoji project icons; the UI maps keys to tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconColor {
    /// Neutral gray.
    Gray,
    /// Red.
    Red,
    /// Orange.
    Orange,
    /// Amber.
    Amber,
    /// Green.
    Green,
    /// Teal.
    Teal,
    /// Blue.
    Blue,
    /// Indigo.
    Indigo,
    /// Purple.
    Purple,
    /// Pink.
    Pink,
}

impl IconColor {
    /// Stable on-disk / wire `snake_case` label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gray => "gray",
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Amber => "amber",
            Self::Green => "green",
            Self::Teal => "teal",
            Self::Blue => "blue",
            Self::Indigo => "indigo",
            Self::Purple => "purple",
            Self::Pink => "pink",
        }
    }

    /// Parses a `snake_case` palette key.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the value is not a known key.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "gray" => Ok(Self::Gray),
            "red" => Ok(Self::Red),
            "orange" => Ok(Self::Orange),
            "amber" => Ok(Self::Amber),
            "green" => Ok(Self::Green),
            "teal" => Ok(Self::Teal),
            "blue" => Ok(Self::Blue),
            "indigo" => Ok(Self::Indigo),
            "purple" => Ok(Self::Purple),
            "pink" => Ok(Self::Pink),
            _ => Err(DomainError::Invalid {
                field: "icon_color",
                reason: "unknown value",
            }),
        }
    }
}

impl std::str::FromStr for IconColor {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

/// Snapshot of project name, description and icon for one-step undo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectIdentity {
    /// Display name.
    pub name: crate::ProjectName,
    /// Optional short description.
    pub description: Option<ProjectDescription>,
    /// Visual identity.
    pub icon: ProjectIcon,
}

/// Visual identity of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProjectIcon {
    /// First letter of the name, drawn by the UI.
    Monogram,
    /// Single-grapheme emoji on a palette colour.
    Emoji {
        /// One grapheme (base emoji plus optional modifiers).
        emoji: String,
        /// Background palette key.
        color: IconColor,
    },
    /// Image file name inside the project's app data directory.
    Image {
        /// File name only (for example `icon.png`).
        file: String,
    },
}

impl ProjectIcon {
    /// Builds an emoji icon after validating a single grapheme.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `emoji` is not exactly one grapheme.
    pub fn emoji(emoji: impl Into<String>, color: IconColor) -> Result<Self, DomainError> {
        let emoji = emoji.into();
        if !is_one_grapheme(&emoji) {
            return Err(DomainError::Invalid {
                field: "emoji",
                reason: "must be exactly one grapheme",
            });
        }
        Ok(Self::Emoji { emoji, color })
    }
}

/// Where agents edit files for this project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IsolationMode {
    /// Agent cwd is the project root; edits land in the user's folder.
    InPlace,
    /// One git worktree per agent in the primary repo.
    Worktrees,
}

/// Counts grapheme bases: characters that are not variation selectors, ZWJ, or skin-tone modifiers.
fn is_one_grapheme(value: &str) -> bool {
    let bases = value
        .chars()
        .filter(|ch| !is_grapheme_modifier(*ch))
        .count();
    bases == 1
}

fn is_grapheme_modifier(ch: char) -> bool {
    matches!(ch, '\u{FE0E}' | '\u{FE0F}' | '\u{200D}') || ('\u{1F3FB}'..='\u{1F3FF}').contains(&ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn description_bounds() {
        assert!(ProjectDescription::new("").is_err());
        assert!(ProjectDescription::new("a".repeat(PROJECT_DESCRIPTION_MAX_CHARS)).is_ok());
        let too_long = ProjectDescription::new("a".repeat(PROJECT_DESCRIPTION_MAX_CHARS + 1));
        assert!(too_long.is_err());
        assert!(
            too_long
                .unwrap_err()
                .to_string()
                .contains(&format!("max {PROJECT_DESCRIPTION_MAX_CHARS} characters")),
            "validation error must name the limit"
        );
        assert!(DESCRIPTION_TOO_LONG_REASON.contains(&PROJECT_DESCRIPTION_MAX_CHARS.to_string()));
        assert!(ProjectDescription::new("bad\nline").is_err());
        assert_eq!(
            ProjectDescription::new("  hello  ").unwrap().as_str(),
            "hello"
        );
    }

    #[test]
    fn emoji_one_grapheme() {
        assert!(ProjectIcon::emoji("🚀", IconColor::Blue).is_ok());
        assert!(ProjectIcon::emoji("👍🏻", IconColor::Green).is_ok());
        assert!(ProjectIcon::emoji("ab", IconColor::Red).is_err());
        assert!(ProjectIcon::emoji("", IconColor::Gray).is_err());
    }

    #[test]
    fn icon_color_round_trip() {
        assert_eq!(IconColor::parse("blue").unwrap(), IconColor::Blue);
        assert_eq!(IconColor::Blue.as_str(), "blue");
        assert!(IconColor::parse("nope").is_err());
    }
}
