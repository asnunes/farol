use std::sync::Arc;

use crate::diff::application::{FileDiffs, ReviewScope};
use crate::error::Result;
use crate::lenses::application::{LensReading, ReferenceEvidenceReader, dependencies_now};
use crate::lenses::domain::{LensAnswerRepository, LensCatalogRepository};
use crate::map::application::{GetReview, ReviewSnapshot};

/// The review the screen draws, with what its lenses say and how each answer
/// stands against the review as it is now.
///
/// It wraps the map's own read rather than adding to it: the map knows nothing
/// of lenses, and the lenses need the map, so the dependency points one way.
#[derive(Clone)]
pub struct GetReviewWithLenses {
    review: GetReview,
    catalog: Arc<dyn LensCatalogRepository>,
    answers: Arc<dyn LensAnswerRepository>,
    evidence: ReferenceEvidenceReader,
}

impl GetReviewWithLenses {
    pub fn new(
        review: GetReview,
        catalog: Arc<dyn LensCatalogRepository>,
        answers: Arc<dyn LensAnswerRepository>,
        scope: ReviewScope,
        diffs: FileDiffs,
    ) -> Self {
        Self {
            review,
            catalog,
            answers,
            evidence: ReferenceEvidenceReader::new(scope, diffs),
        }
    }

    pub fn execute(&self) -> Result<(ReviewSnapshot, LensReading)> {
        let snapshot = self.review.execute()?;
        let catalog = self.catalog.read()?;
        let effective = catalog.effective()?;
        let lenses = effective.lenses;
        // Answers of a lens switched off or deleted are kept on disk and left
        // off the screen, so switching it back on brings them back.
        let answers = self
            .answers
            .all()?
            .into_iter()
            .filter_map(|answer| {
                let lens = lenses.iter().find(|l| l.id == answer.lens)?;
                if !matches!(
                    (&answer.target, lens.group),
                    (
                        crate::lenses::domain::LensTarget::Pr,
                        crate::lenses::domain::LensGroup::Pr
                    ) | (
                        crate::lenses::domain::LensTarget::Block { .. },
                        crate::lenses::domain::LensGroup::Block
                    ) | (
                        crate::lenses::domain::LensTarget::File { .. },
                        crate::lenses::domain::LensGroup::File
                    )
                ) {
                    return None;
                }
                let now = dependencies_now(&answer, &snapshot.map, &snapshot.scope);
                let freshness = if self.evidence.matches(&answer) {
                    answer.freshness(
                        &now,
                        &catalog
                            .instructions_version(&lens.id)
                            .expect("resolved configuration"),
                    )
                } else {
                    crate::lenses::domain::Freshness::Outdated { changed: 1 }
                };
                Some((answer, freshness))
            })
            .collect();
        Ok((
            snapshot,
            LensReading {
                imported: catalog.is_imported(),
                lenses,
                answers,
                highlights: effective.highlights,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::application::Aim;
    use crate::lenses::domain::{Freshness, LensGroup};
    use crate::testing::LensFixture;

    #[test]
    fn disabling_or_retargeting_a_lens_hides_its_answer_without_deleting_it() {
        for retarget in [false, true] {
            let fixture = LensFixture::new(&["a.rs"]);
            let answer = fixture.answer("overview", Aim::Pr, "The old explanation.");
            let mut catalog = fixture.catalog.read().unwrap();
            if retarget {
                catalog
                    .configure(&answer.lens, Some(LensGroup::Block), None)
                    .unwrap();
            } else {
                catalog.switch(&answer.lens, false).unwrap();
            }
            fixture.catalog.write(&catalog).unwrap();

            let (_, reading) = fixture.review().execute().unwrap();

            assert!(
                reading.answers.is_empty(),
                "answers for a disabled lens or an old target must not be drawn"
            );
            assert_eq!(
                fixture.answers.find(&answer.lens, &answer.target).unwrap(),
                Some(answer),
                "hiding an answer must not erase the author's work"
            );
        }
    }

    #[test]
    fn changing_only_the_prompt_is_reported_separately_from_changed_code() {
        let fixture = LensFixture::new(&["a.rs"]);
        let answer = fixture.answer("overview", Aim::Pr, "The explanation.");
        let mut catalog = fixture.catalog.read().unwrap();
        catalog
            .update(&answer.lens, None, Some("Ask a different question."))
            .unwrap();
        fixture.catalog.write(&catalog).unwrap();

        let (_, reading) = fixture.review().execute().unwrap();

        assert_eq!(
            reading.answers[0].1,
            Freshness::Outdated { changed: 0 },
            "a prompt change must not pretend the code changed"
        );
        assert_eq!(reading.answers[0].0, answer);
    }
}
