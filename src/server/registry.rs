//! Discover the local server by checking the registered PID against its listener.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::health;
use crate::error::{Error, Result};
use crate::shared::paths::write_json;

/// Where the registry lives, when the environment does not say otherwise.
/// Overridable so a test never writes into the registry of the machine running
/// it — and never stops a server somebody is reading.
const STATE_DIR: &str = "FAROL_STATE_DIR";

/// One running server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerEntry {
    pub port: u16,
    pub pid: u32,
}

impl ServerEntry {
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

pub struct Registry {
    root: PathBuf,
}

impl Registry {
    pub fn open() -> Result<Self> {
        match std::env::var_os(STATE_DIR) {
            Some(dir) => Self::at(dir),
            None => Self::at(default_root()?),
        }
    }

    pub fn at(root: impl Into<PathBuf>) -> Result<Self> {
        let registry = Self {
            root: std::path::absolute(root.into())?,
        };
        std::fs::create_dir_all(registry.servers_dir())?;
        std::fs::create_dir_all(registry.logs_dir())?;
        Ok(registry)
    }

    pub fn servers_dir(&self) -> PathBuf {
        self.root.join("servers")
    }

    /// Where a detached server's output goes. Nobody is watching its terminal,
    /// so a crash has to leave something behind to read.
    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn log_file(&self, port: u16) -> PathBuf {
        self.logs_dir().join(format!("{port}.log"))
    }

    fn file(&self, port: u16) -> PathBuf {
        self.servers_dir().join(format!("{port}.json"))
    }

    pub fn register(&self, entry: &ServerEntry) -> Result<()> {
        write_json(&self.file(entry.port), entry)
    }

    pub fn deregister(&self, port: u16) -> Result<()> {
        forget(&self.file(port))?;
        forget(&self.log_file(port))
    }

    pub fn running(&self) -> Result<Vec<ServerEntry>> {
        let mut entries = Vec::new();
        for file in std::fs::read_dir(self.servers_dir())?.flatten() {
            let path = file.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            match read(&path) {
                Some(entry) if alive(entry.pid) => entries.push(entry),
                _ => forget(&path)?,
            }
        }
        entries.sort_by_key(|e| e.port);
        Ok(entries)
    }

    pub fn answering(&self) -> Result<Vec<ServerEntry>> {
        Ok(self
            .running()?
            .into_iter()
            .filter(health::answers)
            .collect())
    }

    pub fn state_dir(&self) -> &Path {
        &self.root
    }
}

impl crate::review_sessions::domain::ReviewRegistry for Registry {
    fn servers(&self) -> Result<Vec<Box<dyn crate::review_sessions::domain::ReviewHost>>> {
        Ok(self
            .answering()?
            .into_iter()
            .map(|entry| Box::new(entry) as Box<dyn crate::review_sessions::domain::ReviewHost>)
            .collect())
    }
}

/// `$XDG_STATE_HOME/farol`, or the path that variable defaults to.
fn default_root() -> Result<PathBuf> {
    if let Some(state) = std::env::var_os("XDG_STATE_HOME") {
        return Ok(PathBuf::from(state).join("farol"));
    }
    let home = std::env::var_os("HOME")
        .ok_or_else(|| Error::msg("no HOME to keep the list of running servers under"))?;
    Ok(PathBuf::from(home).join(".local/state/farol"))
}

/// Whether the process behind an entry is still there.
///
/// Signal 0 checks for the process without touching it. `EPERM` means it exists
/// and belongs to somebody else, which still counts as running. A recycled pid
/// would read as alive — the window for that is small enough to live with, and
/// the alternative is recording a start time and trusting clocks.
fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 sends nothing; it only asks whether the pid could be
    // signalled.
    let sent = unsafe { libc::kill(pid as libc::pid_t, 0) };
    sent == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

fn read(path: &Path) -> Option<ServerEntry> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Delete, treating "it was already gone" as success — which is the state the
/// caller wanted either way.
fn forget(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A registry of its own, so tests never see the machine's real one. That
    /// `open()` reads the same directory out of the environment is proved from
    /// outside, in `tests/server.rs`, where the whole point is a separate
    /// process.
    fn registry() -> (tempfile::TempDir, Registry) {
        let dir = tempfile::tempdir().unwrap();
        let registry = Registry::at(dir.path()).unwrap();
        (dir, registry)
    }

    fn entry(port: u16) -> ServerEntry {
        ServerEntry {
            port,
            pid: std::process::id(),
        }
    }

    /// The pid of a process that has certainly finished.
    fn dead_pid() -> u32 {
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();
        pid
    }

    #[test]
    fn a_registered_server_comes_back_whole() {
        let (_dir, registry) = registry();
        registry.register(&entry(4600)).unwrap();

        assert_eq!(registry.running().unwrap(), vec![entry(4600)]);
    }

    #[test]
    fn servers_are_listed_in_port_order_however_they_were_written() {
        // The list is read from a directory, and directory order is nobody's
        // idea of an order.
        let (_dir, registry) = registry();
        for port in [4603, 4600, 4601] {
            registry.register(&entry(port)).unwrap();
        }

        let ports: Vec<_> = registry.running().unwrap().iter().map(|e| e.port).collect();
        assert_eq!(ports, vec![4600, 4601, 4603]);
    }

    #[test]
    fn a_server_whose_process_is_gone_is_dropped_and_its_file_deleted() {
        // A server killed with -9, or gone with its terminal, never got to take
        // itself out. Reading the registry is what cleans it up.
        let (_dir, registry) = registry();
        let mut stale = entry(4600);
        stale.pid = dead_pid();
        registry.register(&stale).unwrap();

        assert!(registry.running().unwrap().is_empty());
        assert!(
            !registry.file(4600).exists(),
            "the stale entry should have been deleted, not merely skipped"
        );
    }

    #[test]
    fn rubbish_in_the_registry_reads_as_no_server_rather_than_an_error() {
        // Half a file from an older version is not worth failing a listing for.
        let (_dir, registry) = registry();
        std::fs::write(registry.file(4600), "{ not json").unwrap();

        assert!(registry.running().unwrap().is_empty());
    }

    #[test]
    fn opening_a_registry_creates_the_places_it_writes_to() {
        let dir = tempfile::tempdir().unwrap();
        let registry = Registry::at(dir.path().join("state")).unwrap();

        assert!(registry.servers_dir().is_dir());
        assert!(registry.logs_dir().is_dir());
    }
}
