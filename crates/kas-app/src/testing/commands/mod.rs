//! Fakes for command ports: system monitor, runner, progress parsers, run logs.

mod monitor;
mod progress;
mod run_log;
mod runner;
mod spawner;

pub use monitor::FakeSystemMonitor;
pub use progress::{FakeProgressParser, FakeProgressParsers};
pub use run_log::FakeRunLogStore;
pub use runner::{FakeCommandRunner, FakeProcess, FakeProcessScript};
pub use spawner::FakeProcessSpawner;
