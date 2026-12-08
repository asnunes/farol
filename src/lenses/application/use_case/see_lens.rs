use crate::error::{Error, Result};
use crate::lenses::application::{GetReviewWithLenses, reading_files};
use crate::lenses::domain::{Freshness, LensId, LensTarget};
use crate::progress::application::ProgressStore;

/// A click accepts only the current explanation and code; removal needs only its stable key.
#[derive(Clone)]
pub struct SeeLens {
    review: GetReviewWithLenses,
    progress: ProgressStore,
}

impl SeeLens {
    pub fn new(review: GetReviewWithLenses, progress: ProgressStore) -> Self {
        Self { review, progress }
    }

    pub fn execute(
        &self,
        id: &LensId,
        target: &LensTarget,
        seen: bool,
        displayed: &str,
        at: &str,
    ) -> Result<()> {
        let mut progress = self.progress.load()?;
        if !seen {
            progress.unsee(&format!("{id}/{}", target.file_name()));
            return self.progress.save(&progress);
        }
        let (snapshot, reading) = self.review.execute()?;
        let (answer, freshness) = reading
            .on(target)
            .into_iter()
            .find(|l| &l.lens.id == id)
            .and_then(|l| l.answer)
            .ok_or(Error::ReadContentChanged)?;
        if matches!(freshness, Freshness::Outdated { changed } if changed > 0) {
            return Err(Error::ReadContentChanged);
        }
        let files = reading_files(answer, &snapshot.map, &snapshot.scope);
        if answer.read_version(&files) != displayed {
            return Err(Error::ReadContentChanged);
        }
        progress.see(
            &answer.seen_key(),
            &answer.fingerprint(),
            files.into_iter().map(|f| (f.path, f.blob)).collect(),
            answer.represented_paths.clone(),
            at,
        );
        self.progress.save(&progress)
    }
}
