use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::Result;

pub const PROGRESS_VERSION: u32 = 1;

/// A file the reviewer marked as read, pinned to the content it had at the time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewedFile {
    pub path: String,
    /// Hash of the file contents *after* the change — deliberately not the diff
    /// text. Hashing the diff would reopen the whole branch on a rebase that
    /// only shifted context lines.
    pub content_hash: String,
    pub at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub viewed: Vec<ViewedFile>,
    /// Lenses the reviewer marked as seen, each pinned to the answer it had.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lenses: Vec<SeenLens>,
}

/// A lens answer the reviewer has read. Pinned to the answer's fingerprint,
/// so a lens the session rewrites comes back unseen, the way a file that
/// changed comes back unread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenLens {
    pub represented_paths: BTreeSet<String>,
    pub key: String,
    pub fingerprint: String,
    pub at: String,
    /// The content of each file the answer covered when the reader saw it,
    /// path to blob. What lets a rewrite of a block's lens leave alone the
    /// files of the block that did not change: the reader still read those.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub covered: BTreeMap<String, String>,
}

impl Progress {
    pub fn new() -> Self {
        Self {
            version: PROGRESS_VERSION,
            viewed: Vec::new(),
            lenses: Vec::new(),
        }
    }

    /// Read *and* still current. A file whose hash moved on is not read anymore,
    /// which is what reopens it after the author changes it.
    pub fn is_current(&self, path: &str, content_hash: &str) -> bool {
        self.viewed
            .iter()
            .any(|v| v.path == path && v.content_hash == content_hash)
    }

    pub fn mark(
        &mut self,
        path: impl Into<String>,
        content_hash: impl Into<String>,
        at: impl Into<String>,
    ) {
        let path = path.into();
        self.viewed.retain(|v| v.path != path);
        self.viewed.push(ViewedFile {
            path,
            content_hash: content_hash.into(),
            at: at.into(),
        });
    }

    pub fn unmark(&mut self, path: &str) {
        self.viewed.retain(|v| v.path != path);
    }

    /// Seen, and still the same answer.
    pub fn has_seen(&self, key: &str, fingerprint: &str) -> bool {
        self.lenses
            .iter()
            .any(|l| l.key == key && l.fingerprint == fingerprint)
    }

    /// Whether the reader saw some version of the lens at `key` while it
    /// covered this file at this content.
    pub fn saw_file(&self, key: &str, path: &str, blob: &str) -> bool {
        self.lenses
            .iter()
            .any(|l| l.key == key && l.covered.get(path).is_some_and(|b| b == blob))
    }

    pub fn see(
        &mut self,
        key: &str,
        fingerprint: &str,
        covered: BTreeMap<String, String>,
        represented_paths: BTreeSet<String>,
        at: &str,
    ) {
        self.lenses.retain(|l| l.key != key);
        self.lenses.push(SeenLens {
            represented_paths,
            key: key.into(),
            fingerprint: fingerprint.into(),
            at: at.into(),
            covered,
        });
    }

    pub fn unsee(&mut self, key: &str) {
        self.lenses.retain(|l| l.key != key);
    }

    /// How many of `paths` are read at their current hash.
    pub fn count_current<'a>(&self, paths: impl Iterator<Item = (&'a str, &'a str)>) -> usize {
        paths.filter(|(p, h)| self.is_current(p, h)).count()
    }
}

pub trait ProgressRepository: Send + Sync {
    fn load(&self) -> Result<Progress>;
    fn save(&self, progress: &Progress) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marking_then_asking_with_the_same_hash_says_read() {
        let mut p = Progress::new();
        p.mark("a.rs", "hash-1", "now");
        assert!(p.is_current("a.rs", "hash-1"));
    }

    #[test]
    fn changed_content_reopens_the_file() {
        let mut p = Progress::new();
        p.mark("a.rs", "hash-1", "now");
        assert!(!p.is_current("a.rs", "hash-2"));
    }

    #[test]
    fn a_rebase_that_only_moves_context_keeps_the_file_read() {
        // Same post-change content, different diff text: the hash is of the
        // content, so nothing reopens.
        let mut p = Progress::new();
        p.mark("a.rs", "content-hash", "now");
        assert!(p.is_current("a.rs", "content-hash"));
    }

    #[test]
    fn marking_twice_does_not_duplicate() {
        let mut p = Progress::new();
        p.mark("a.rs", "hash-1", "then");
        p.mark("a.rs", "hash-2", "now");
        assert_eq!(p.viewed.len(), 1);
        assert_eq!(p.viewed[0].content_hash, "hash-2");
    }

    #[test]
    fn unmark_removes_it() {
        let mut p = Progress::new();
        p.mark("a.rs", "hash-1", "now");
        p.unmark("a.rs");
        assert!(!p.is_current("a.rs", "hash-1"));
    }

    #[test]
    fn counting_ignores_files_whose_hash_moved_on() {
        let mut p = Progress::new();
        p.mark("a.rs", "h1", "now");
        p.mark("b.rs", "old", "now");
        let files = [("a.rs", "h1"), ("b.rs", "new"), ("c.rs", "h3")];
        assert_eq!(p.count_current(files.iter().copied()), 1);
    }
}
