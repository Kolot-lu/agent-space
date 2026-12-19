//! Device profile, load budget and the resource governor.

mod budget;
mod gate;
mod governor;
mod profile_table;

pub use budget::{derive_budget, derived_limits, detect_profile};
pub use gate::background_gate;
pub use governor::ResourceGovernor;
