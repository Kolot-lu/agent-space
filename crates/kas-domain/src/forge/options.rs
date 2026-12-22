//! The four pull-request behaviour switches.

use serde::{Deserialize, Serialize};

/// One of the four pull-request behaviour switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgeOption {
    /// Approve opens a pull request for mapped repos.
    PrOnApprove,
    /// Unresolved review threads become fix tasks.
    CommentsToFixTasks,
    /// Merge waits for green CI.
    RequireCiGreen,
    /// The agent branch is deleted on the forge after merge.
    DeleteBranchAfterMerge,
}

impl ForgeOption {
    const fn bit(self) -> u8 {
        match self {
            Self::PrOnApprove => 1,
            Self::CommentsToFixTasks => 2,
            Self::RequireCiGreen => 4,
            Self::DeleteBranchAfterMerge => 8,
        }
    }
}

/// The four switches as a set. Defaults keep every option on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ForgeOptions(u8);

impl Default for ForgeOptions {
    fn default() -> Self {
        Self(0b1111)
    }
}

impl ForgeOptions {
    /// Same set with `option` switched on or off.
    #[must_use]
    pub const fn with(self, option: ForgeOption, on: bool) -> Self {
        if on {
            Self(self.0 | option.bit())
        } else {
            Self(self.0 & !option.bit())
        }
    }

    /// Whether `option` is on.
    #[must_use]
    pub const fn get(self, option: ForgeOption) -> bool {
        self.0 & option.bit() != 0
    }
}
