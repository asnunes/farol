mod name_book;

pub use name_book::{NameBook, Names};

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
