use std::path::{Path, PathBuf};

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
        open_reviews: impl IntoIterator<Item = (PathBuf, Names)>,
        configure: impl FnOnce() -> Result<()>,
    ) -> Result<Names> {
        let occupied = open_reviews
            .into_iter()
            .filter(|(root, _)| root != request.root)
            .map(|(_, names)| format!("{}/{}", names.repo, names.alias))
            .collect();
        let mut candidate = self.book.clone();
        let names = candidate.assign(
            request.common,
            request.root,
            request.origin_project,
            request.alias,
            &occupied,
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
    pub origin_project: Option<&'a str>,
    pub alias: Option<&'a str>,
}
