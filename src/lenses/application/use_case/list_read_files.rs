use crate::diff::application::ReviewScope;
use crate::error::{Error, Result};
use crate::lenses::application::GetReviewWithLenses;
use crate::map::domain::MapError;
use crate::progress::application::ProgressStore;

/// List the files the reviewer has read, as GitHub is told about them. The
/// same answer the screen draws — ticked, or covered by the block's lenses —
/// so a file shown read is a file marked read on the pull request.
#[derive(Clone)]
pub struct ListReadFiles {
    progress: ProgressStore,
    scope: ReviewScope,
    review: GetReviewWithLenses,
}

impl ListReadFiles {
    pub fn new(progress: ProgressStore, scope: ReviewScope, review: GetReviewWithLenses) -> Self {
        Self {
            progress,
            scope,
            review,
        }
    }

    pub fn execute(&self) -> Result<Vec<String>> {
        match self.review.execute() {
            Ok((snapshot, lenses)) => Ok(lenses.read_paths(&snapshot)),
            // No map means no blocks, so nothing is covered; the ticks still are.
            Err(Error::Map(MapError::NoMap { .. })) => {
                self.progress.current_paths(&self.scope.get()?.files)
            }
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::application::FileDiffs;
    use crate::lenses::application::{Aim, SeeLens, reading_files};
    use crate::lenses::domain::{LensCatalog, LensCatalogRepository};
    use crate::map::application::GetReview;
    use crate::testing::{
        FakeDiffSource, InMemoryLensAnswers, InMemoryLensCatalog, InMemoryProgressRepository,
        LensFixture, slug, use_case_setup,
    };
    use std::sync::Arc;

    #[test]
    fn the_files_offered_to_github_include_files_seen_through_a_block_lens() {
        let fixture = LensFixture::new(&["a.rs", "b.rs"]);
        let answer = fixture.answer("summary", Aim::Block(slug("core")), "The block behavior.");
        let (snapshot, _) = fixture.review().execute().unwrap();
        let version = answer.read_version(&reading_files(&answer, &snapshot.map, &snapshot.scope));
        SeeLens::new(fixture.review(), fixture.progress.clone())
            .execute(&answer.lens, &answer.target, true, &version, "now")
            .unwrap();

        let files = ListReadFiles::new(
            fixture.progress.clone(),
            fixture.scope.clone(),
            fixture.review(),
        )
        .execute()
        .unwrap();

        assert_eq!(
            files,
            vec!["a.rs", "b.rs"],
            "GitHub must receive the same derived file marks as the review"
        );
    }

    #[test]
    fn without_a_map_only_current_in_scope_direct_marks_are_returned() {
        let paths = ["current.rs", "changed.rs"];
        let (map, scope) = use_case_setup(&paths);
        let diffs = FileDiffs::new(Arc::new(FakeDiffSource::with_paths(&paths)));
        let progress = ProgressStore::new(
            Arc::new(InMemoryProgressRepository::default()),
            diffs.clone(),
        );
        let mut marks = progress.load().unwrap();
        marks.mark("current.rs", "hash-of-current.rs", "now");
        marks.mark("changed.rs", "old-content", "before");
        marks.mark("gone.rs", "hash-of-gone.rs", "before");
        progress.save(&marks).unwrap();
        let review = GetReviewWithLenses::new(
            GetReview::new(map.versions, scope.clone(), progress.clone()),
            Arc::new(InMemoryLensCatalog::default()),
            Arc::new(InMemoryLensAnswers::default()),
            scope.clone(),
            diffs,
        );

        let files = ListReadFiles::new(progress, scope, review)
            .execute()
            .unwrap();

        assert_eq!(
            files,
            vec!["current.rs"],
            "missing a map must preserve direct marks without publishing outdated or removed files"
        );
    }

    #[test]
    fn an_invalid_catalog_is_reported_instead_of_silently_falling_back_to_direct_marks() {
        let fixture = LensFixture::new(&["a.rs"]);
        let invalid: LensCatalog = serde_json::from_value(serde_json::json!({"lenses":[{
            "id":"summary", "title":"Summary", "group":"block", "prompt":"Explain the block.",
            "highlights":[{"highlightId":"missing", "additionalPrompt":null}]
        }]}))
        .unwrap();
        fixture.catalog.write(&invalid).unwrap();

        let error = ListReadFiles::new(
            fixture.progress.clone(),
            fixture.scope.clone(),
            fixture.review(),
        )
        .execute()
        .unwrap_err();

        assert!(
            error.to_string().contains("missing"),
            "only an absent map permits fallback; configuration failures must remain visible: {error}"
        );
    }
}
