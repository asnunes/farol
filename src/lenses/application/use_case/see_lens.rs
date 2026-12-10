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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::application::Aim;
    use crate::lenses::domain::{LensAnswer, LensAnswerRepository, LensCatalogRepository};
    use crate::testing::{LensFixture, slug};

    fn displayed(fixture: &LensFixture, answer: &LensAnswer) -> String {
        let (snapshot, _) = fixture.review().execute().unwrap();
        answer.read_version(&reading_files(answer, &snapshot.map, &snapshot.scope))
    }

    #[test]
    fn marking_a_lens_records_the_displayed_answer_and_current_block_files() {
        let fixture = LensFixture::new(&["a.rs", "b.rs"]);
        let answer = fixture.answer("summary", Aim::Block(slug("core")), "The block behavior.");
        let see = SeeLens::new(fixture.review(), fixture.progress.clone());

        see.execute(
            &answer.lens,
            &answer.target,
            true,
            &displayed(&fixture, &answer),
            "now",
        )
        .unwrap();

        let progress = fixture.progress.load().unwrap();
        assert!(progress.has_seen(&answer.seen_key(), &answer.fingerprint()));
        for path in ["a.rs", "b.rs"] {
            assert!(
                progress.saw_file(&answer.seen_key(), path, &format!("hash-of-{path}")),
                "the block mark must pin every accepted file version"
            );
        }
    }

    #[test]
    fn outdated_code_or_an_old_page_cannot_grant_a_new_seen_mark() {
        for code_changed in [false, true] {
            let fixture = LensFixture::new(&["a.rs"]);
            let mut answer =
                fixture.answer("summary", Aim::Block(slug("core")), "The block behavior.");
            let version = displayed(&fixture, &answer);
            if code_changed {
                answer.covers[0].blob = "older-code".into();
                fixture.answers.write(&answer).unwrap();
            }
            let see = SeeLens::new(fixture.review(), fixture.progress.clone());

            let error = see
                .execute(
                    &answer.lens,
                    &answer.target,
                    true,
                    if code_changed { &version } else { "older-page" },
                    "now",
                )
                .unwrap_err();

            assert!(matches!(error, Error::ReadContentChanged));
            assert!(
                fixture.progress.load().unwrap().lenses.is_empty(),
                "a refused click must not change progress"
            );
        }
    }

    #[test]
    fn changing_only_instructions_does_not_prevent_reading_the_displayed_code() {
        let fixture = LensFixture::new(&["a.rs"]);
        let answer = fixture.answer("summary", Aim::Block(slug("core")), "The block behavior.");
        let version = displayed(&fixture, &answer);
        let mut catalog = fixture.catalog.read().unwrap();
        catalog
            .update(&answer.lens, None, Some("Another question."))
            .unwrap();
        fixture.catalog.write(&catalog).unwrap();

        SeeLens::new(fixture.review(), fixture.progress.clone())
            .execute(&answer.lens, &answer.target, true, &version, "now")
            .unwrap();

        assert!(
            fixture
                .progress
                .load()
                .unwrap()
                .has_seen(&answer.seen_key(), &answer.fingerprint()),
            "instruction freshness belongs to authorship, not to accepting unchanged displayed code"
        );
    }

    #[test]
    fn removing_a_mark_after_its_answer_disappears_preserves_other_marks() {
        let fixture = LensFixture::new(&["a.rs"]);
        let answer = fixture.answer("summary", Aim::Block(slug("core")), "The block behavior.");
        let see = SeeLens::new(fixture.review(), fixture.progress.clone());
        see.execute(
            &answer.lens,
            &answer.target,
            true,
            &displayed(&fixture, &answer),
            "before",
        )
        .unwrap();
        let mut progress = fixture.progress.load().unwrap();
        progress.mark("a.rs", "hash-of-a.rs", "direct");
        progress.see(
            "another-lens/pr",
            "other",
            Default::default(),
            Default::default(),
            "before",
        );
        fixture.progress.save(&progress).unwrap();
        fixture.answers.replace(&[]).unwrap();

        see.execute(&answer.lens, &answer.target, false, "obsolete-page", "now")
            .unwrap();

        let saved = fixture.progress.load().unwrap();
        assert!(
            !saved.has_seen(&answer.seen_key(), &answer.fingerprint()),
            "removal needs only the stable lens key, even without an answer"
        );
        assert!(saved.has_seen("another-lens/pr", "other"));
        assert!(saved.is_current("a.rs", "hash-of-a.rs"));
    }
}
