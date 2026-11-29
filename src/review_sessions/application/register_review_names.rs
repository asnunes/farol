use std::collections::BTreeSet;
use std::path::Path;

use crate::error::Result;
use crate::review_sessions::domain::{NameBook, NameBookRepository, Names};

pub struct RegisterReviewNames {
    book: NameBook,
    repository: Box<dyn NameBookRepository>,
}

impl RegisterReviewNames {
    pub fn new(repository: Box<dyn NameBookRepository>) -> Result<Self> {
        Ok(Self {
            book: repository.read()?,
            repository,
        })
    }

    pub fn execute(
        &mut self,
        request: ReviewNameRequest<'_>,
        configure: impl FnOnce() -> Result<()>,
    ) -> Result<Names> {
        let mut candidate = self.book.clone();
        let names = candidate.assign(
            request.common,
            request.root,
            request.project,
            request.alias,
            request.occupied,
        )?;
        // A collision must leave the review mode alone, and a refused mode
        // change must leave the previously remembered alias available.
        configure()?;
        self.repository.write(&candidate)?;
        self.book = candidate;
        Ok(names)
    }
}

pub struct ReviewNameRequest<'a> {
    pub common: &'a Path,
    pub root: &'a Path,
    pub project: &'a str,
    pub alias: Option<&'a str>,
    pub occupied: &'a BTreeSet<String>,
}
