use crate::comments::domain::{Comment, Stage};
use crate::error::Result;

/// Where comments are kept. A trait for the same reason the map has one: the
/// use cases should not know that this is a folder of files.
pub trait CommentStore: Send + Sync {
    fn list(&self) -> Result<Found>;
    fn save(&self, comment: &Comment) -> Result<()>;
    /// Whether there was one to close.
    fn close(&self, id: &str) -> Result<bool>;
}

/// What a read of the store turned up.
///
/// The comments are only half of it. These are files a person is invited to
/// open and edit, so one of them will eventually come back malformed — and one
/// bad file must not cost the whole review. It gets skipped, and it gets named:
/// skipping quietly is how a comment somebody wrote disappears without a word,
/// which is worse than the error it was avoiding.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Found {
    /// Threads on lines the diff still prints.
    pub comments: Vec<Comment>,
    /// Threads whose lines the diff no longer prints: the code moved, or the
    /// file left the review. Kept apart rather than dropped, because the
    /// conversation is still the reader's and the agent may still be answering.
    pub drifted: Vec<Comment>,
    pub unreadable: Vec<Unreadable>,
}

impl Found {
    /// The threads held back for the agent, in the order they go: the one
    /// queued first goes first, and an id breaks a tie in the same second.
    pub fn queue(&self) -> Vec<&Comment> {
        let mut queued: Vec<&Comment> = self
            .comments
            .iter()
            .chain(&self.drifted)
            .filter(|comment| {
                comment
                    .conversation
                    .waiting
                    .as_ref()
                    .is_some_and(|waiting| waiting.stage == Stage::Queued)
            })
            .collect();
        queued.sort_by_key(|comment| {
            let since = comment
                .conversation
                .waiting
                .as_ref()
                .map(|w| w.since.clone());
            (
                since.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0),
                comment.id.clone(),
            )
        });
        queued
    }

    /// Whether the agent is still on a thread it was handed.
    pub fn in_flight(&self) -> bool {
        self.comments
            .iter()
            .chain(&self.drifted)
            .any(Comment::in_flight)
    }
}

/// A file that could not be turned into a comment, and everything that can
/// still be said about it.
///
/// What broke is the header, which is the part that says where the comment
/// belongs — so half the time there is no reviewed file left to name. When
/// there is, it is what the reviewer is told, because that is the language the
/// review is read in. When there is not, they get the start of what they wrote,
/// which is how a person recognises their own comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable {
    /// The file to open to fix it, from where the reviewer is standing.
    pub file: String,
    /// The reviewed file it was written about, when the header still says.
    pub about: Option<String>,
    /// The start of what they wrote, when it does not.
    pub excerpt: Option<String>,
    pub why: Unread,
}

/// What the header is missing. A closed set, so the wording lives with the
/// presentation rather than being built where the file is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// No `---` header at all.
    NoHeader,
    /// Nothing saying which file it is about.
    NoPath,
    /// Nothing saying which lines, or something that is not a range.
    NoLines,
    /// A side that is neither `old` nor `new`. A missing one is not this: it
    /// means the new side, which is all farol could write for a long time.
    /// Something else written there is a guess nobody should make, because
    /// guessing wrong puts the comment on the column the reviewer was not
    /// reading.
    BadSide,
    /// A lens or a block that cannot be read back: an id farol would not
    /// write, or a lens with nothing saying what it is on.
    BadSubject,
    BadDestination,
}
