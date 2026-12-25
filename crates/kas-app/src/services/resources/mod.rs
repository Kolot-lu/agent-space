//! Device profile, load budget and the resource governor.

mod budget;
mod disk;
mod gate;
mod governor;
mod pace;
mod profile_table;

pub use budget::{auto_live_cap, derive_budget, derived_limits, detect_profile};
pub use disk::DiskLevel;
pub(crate) use disk::{disk_free_percent, disk_level, disk_needed_bytes};
pub use gate::background_gate;
pub use governor::ResourceGovernor;
pub use pace::IndexPlan;
