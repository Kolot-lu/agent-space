//! Scripted fakes for the Preview ports.

use crate::AppResult;
use crate::ports::{
    AgentRoot, AgentRoots, ListeningPorts, ListeningSocket, ProcessInfo, ScreenshotTaker,
};
use crate::testing::util::lock;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// Listening sockets set by the test.
#[derive(Default)]
pub struct FakeListening {
    sockets: Mutex<Vec<ListeningSocket>>,
}

impl FakeListening {
    /// Replaces the listing.
    pub fn set(&self, sockets: Vec<ListeningSocket>) {
        *lock(&self.sockets) = sockets;
    }
}

impl ListeningPorts for FakeListening {
    fn listening(&self) -> AppResult<Vec<ListeningSocket>> {
        Ok(lock(&self.sockets).clone())
    }
}

#[derive(Default)]
struct Table {
    parents: HashMap<u32, u32>,
    cwds: HashMap<u32, PathBuf>,
    cmdlines: HashMap<u32, Vec<String>>,
}

/// A process table set by the test.
#[derive(Default)]
pub struct FakeProcesses {
    table: Mutex<Table>,
    refreshes: Mutex<u32>,
}

impl FakeProcesses {
    /// Adds or replaces a process.
    pub fn set(&self, pid: u32, parent: u32, cwd: Option<&str>, argv: &[&str]) {
        let mut table = lock(&self.table);
        table.parents.insert(pid, parent);
        match cwd {
            Some(dir) => table.cwds.insert(pid, PathBuf::from(dir)),
            None => table.cwds.remove(&pid),
        };
        table
            .cmdlines
            .insert(pid, argv.iter().map(|arg| (*arg).to_owned()).collect());
    }

    /// How many snapshots were taken.
    pub fn refreshes(&self) -> u32 {
        *lock(&self.refreshes)
    }
}

impl ProcessInfo for FakeProcesses {
    fn refresh(&self) {
        *lock(&self.refreshes) += 1;
    }

    fn parents(&self) -> HashMap<u32, u32> {
        lock(&self.table).parents.clone()
    }

    fn cwd(&self, pid: u32) -> Option<PathBuf> {
        lock(&self.table).cwds.get(&pid).cloned()
    }

    fn cmdline(&self, pid: u32) -> Vec<String> {
        lock(&self.table)
            .cmdlines
            .get(&pid)
            .cloned()
            .unwrap_or_default()
    }
}

/// Agent roots set by the test.
#[derive(Default)]
pub struct FakeAgentRoots {
    roots: Mutex<Vec<AgentRoot>>,
}

impl FakeAgentRoots {
    /// Replaces the roots.
    pub fn set(&self, roots: Vec<AgentRoot>) {
        *lock(&self.roots) = roots;
    }
}

#[async_trait::async_trait]
impl AgentRoots for FakeAgentRoots {
    async fn roots(&self) -> AppResult<Vec<AgentRoot>> {
        Ok(lock(&self.roots).clone())
    }
}

/// One recorded capture: URL, window size and wait.
pub(super) type Capture = (String, (u32, u32), u32);

/// A browser double: returns a fixed PNG and records what it was asked.
pub struct FakeScreenshotTaker {
    browser: Mutex<Option<PathBuf>>,
    png: Mutex<Vec<u8>>,
    captures: Mutex<Vec<Capture>>,
    overrides: Mutex<Vec<Option<String>>>,
}

impl Default for FakeScreenshotTaker {
    fn default() -> Self {
        Self::new(b"\x89PNG fake")
    }
}

impl FakeScreenshotTaker {
    /// A taker with a browser installed that returns `png`.
    #[must_use]
    pub fn new(png: &[u8]) -> Self {
        Self {
            browser: Mutex::new(Some(PathBuf::from("/fake/browser"))),
            png: Mutex::new(png.to_vec()),
            captures: Mutex::new(Vec::new()),
            overrides: Mutex::new(Vec::new()),
        }
    }

    /// Installs or removes the browser.
    pub fn set_browser(&self, browser: Option<&str>) {
        *lock(&self.browser) = browser.map(PathBuf::from);
    }

    /// Replaces the PNG bytes returned by later captures.
    pub fn set_png(&self, png: &[u8]) {
        *lock(&self.png) = png.to_vec();
    }

    /// Every `(url, size, wait_ms)` captured so far.
    #[must_use]
    pub fn captures(&self) -> Vec<(String, (u32, u32), u32)> {
        lock(&self.captures).clone()
    }

    /// The override path of every lookup so far.
    #[must_use]
    pub fn overrides(&self) -> Vec<Option<String>> {
        lock(&self.overrides).clone()
    }
}

#[async_trait::async_trait]
impl ScreenshotTaker for FakeScreenshotTaker {
    async fn capture(&self, url: &str, size: (u32, u32), wait_ms: u32) -> AppResult<Vec<u8>> {
        lock(&self.captures).push((url.to_owned(), size, wait_ms));
        Ok(lock(&self.png).clone())
    }

    fn browser(&self, override_path: Option<&str>) -> Option<PathBuf> {
        lock(&self.overrides).push(override_path.map(str::to_owned));
        lock(&self.browser).clone()
    }
}
