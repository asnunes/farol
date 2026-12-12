mod name_book;
mod review_info;
mod review_registry;

pub use name_book::{NameBook, Names};
pub use review_info::{ListedReview, ReviewInfo};
pub use review_registry::*;

pub trait NameBookRepository: Send + Sync {
    fn read(&self) -> crate::error::Result<NameBook>;
    fn write(&self, book: &NameBook) -> crate::error::Result<()>;
}

#[derive(Debug, thiserror::Error)]
pub enum NameError {
    #[error("use a non-empty kebab-case review name")]
    InvalidAlias,
    #[error("review '{0}' is already open. Choose another --name.")]
    AliasInUse(String),
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(
        "Run farol connect inside the Codex or Claude Code session that should answer this review."
    )]
    MissingAgent,
    #[error("No open review for this worktree. Run farol open first.")]
    NotOpen,
    #[error("Review closed. Run farol open first.")]
    Closed,
    #[error("no open review '{0}'. Run farol reviews to list them.")]
    UnknownReview(String),
}
