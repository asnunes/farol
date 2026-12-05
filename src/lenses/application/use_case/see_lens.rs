use std::sync::Arc;

use crate::diff::application::ReviewScope;
use crate::error::{Error, Result};
use crate::lenses::application::covered_now;
use crate::lenses::domain::{LensAnswerRepository, LensId, LensTarget};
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

    pub fn execute(
        &self,
        id: &LensId,
        target: &LensTarget,
        seen: bool,
        displayed: &str,
        at: &str,
    ) -> Result<()> {
        let answer = self
            .answers
            .find(id, target)?
            .filter(|answer| &answer.target == target && !answer.is_empty())
            .ok_or(Error::ReadContentChanged)?;
        let block_files = if let LensTarget::Block { slug } = target {
            let map = self.versions.require_current()?;
            if map.block(slug).is_none() {
                return Err(Error::ReadContentChanged);
            }
            covered_now(target, &map, self.scope.get()?)
        } else {
            Vec::new()
        };
        if answer.read_version(&block_files) != displayed {
            return Err(Error::ReadContentChanged);
        }
        let mut progress = self.progress.load()?;
        if seen {
            let covered = match target {
                LensTarget::Block { .. } => {
                    block_files.into_iter().map(|f| (f.path, f.blob)).collect()
                }
                _ => answer.covered(),
            };
            progress.see(&answer.seen_key(), &answer.fingerprint(), covered, at);
        } else {
            progress.unsee(&answer.seen_key());
        }
        self.progress.save(&progress)
    }
}
