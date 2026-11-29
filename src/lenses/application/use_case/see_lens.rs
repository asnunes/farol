use std::sync::Arc;

use crate::diff::application::ReviewScope;
use crate::error::Result;
use crate::lenses::application::covered_now;
use crate::lenses::domain::{LensAnswerRepository, LensError, LensId, LensTarget};
use crate::map::application::MapVersions;
use crate::progress::application::ProgressStore;

/// Mark a lens as seen by the reviewer, or take the mark back.
///
/// Kept with the reading progress, which the server writes, and pinned to the
/// answer's words and, for block lenses, the files the reader accepted.
#[derive(Clone)]
pub struct SeeLens {
    answers: Arc<dyn LensAnswerRepository>,
    versions: MapVersions,
    scope: ReviewScope,
    progress: ProgressStore,
}

impl SeeLens {
    pub fn new(
        answers: Arc<dyn LensAnswerRepository>,
        progress: ProgressStore,
        versions: MapVersions,
        scope: ReviewScope,
    ) -> Self {
        Self {
            answers,
            progress,
            versions,
            scope,
        }
    }

    pub fn execute(&self, id: &LensId, target: &LensTarget, seen: bool, at: &str) -> Result<()> {
        let answer = self
            .answers
            .find(id, target)?
            .filter(|answer| &answer.target == target)
            .ok_or_else(|| LensError::NothingToKeep { id: id.to_string() })?;
        let mut progress = self.progress.load()?;
        if seen {
            // A block tick accepts the files currently on screen, even before
            // the author refreshes the answer for the new commit.
            let covered = if matches!(target, LensTarget::Block { .. }) {
                let map = self.versions.require_current()?;
                covered_now(target, &map, self.scope.get()?)
                    .into_iter()
                    .map(|f| (f.path, f.blob))
                    .collect()
            } else {
                answer.covered()
            };
            progress.see(&answer.seen_key(), &answer.fingerprint(), covered, at);
        } else {
            progress.unsee(&answer.seen_key());
        }
        self.progress.save(&progress)
    }
}
