use std::path::{Path, PathBuf};

use super::domain::{NameBook, NameBookRepository};
use crate::error::Result;
use crate::shared::paths::write_json;

pub struct JsonNameBookRepository {
    file: PathBuf,
}

impl JsonNameBookRepository {
    pub fn new(directory: &Path) -> Self {
        Self {
            file: directory.join("review-names.json"),
        }
    }
}

impl NameBookRepository for JsonNameBookRepository {
    fn read(&self) -> Result<NameBook> {
        match std::fs::read(&self.file) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(NameBook::default()),
            Err(e) => Err(e.into()),
        }
    }

    fn write(&self, book: &NameBook) -> Result<()> {
        write_json(&self.file, book)
    }
}
