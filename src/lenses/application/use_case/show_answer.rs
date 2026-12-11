use std::sync::Arc;

use crate::error::Result;
use crate::lenses::application::Aim;
use crate::lenses::domain::{
    LensAnswer, LensAnswerRepository, LensCatalogRepository, LensId, LensTarget,
};

/// What a lens says about one target, for the session to read back.
#[derive(Clone)]
pub struct ShowAnswer {
    answers: Arc<dyn LensAnswerRepository>,
    catalog: Arc<dyn LensCatalogRepository>,
}

impl ShowAnswer {
    pub fn new(
        answers: Arc<dyn LensAnswerRepository>,
        catalog: Arc<dyn LensCatalogRepository>,
    ) -> Self {
        Self { answers, catalog }
    }

    pub fn execute(&self, id: &LensId, aim: Aim) -> Result<ShownAnswer> {
        let target = match aim {
            Aim::Pr => LensTarget::Pr,
            Aim::Block(slug) => LensTarget::Block { slug },
            Aim::File(path) => LensTarget::File {
                path: path.as_str().to_string(),
            },
        };
        let catalog = self.catalog.read()?;
        let effective = catalog.effective()?;
        Ok(ShownAnswer {
            instructions_version: catalog.instructions_version(id)?,
            lens: catalog.require(id)?.definition,
            highlights: effective.highlights,
            answer: self
                .answers
                .find(id, &target)?
                .filter(|a| a.target == target),
        })
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownAnswer {
    pub instructions_version: String,
    pub lens: crate::lenses::domain::LensDefinition,
    pub highlights: Vec<crate::lenses::domain::HighlightDefinition>,
    pub answer: Option<LensAnswer>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::LensFixture;

    #[test]
    fn an_unanswered_lens_still_exposes_the_current_instructions() {
        let fixture = LensFixture::new(&["a.rs"]);
        let id = LensId::parse("overview").unwrap();
        let show = ShowAnswer::new(fixture.answers.clone(), fixture.catalog.clone());

        let shown = show.execute(&id, Aim::Pr).unwrap();

        assert!(shown.answer.is_none());
        assert_eq!(
            shown.instructions_version,
            fixture
                .catalog
                .read()
                .unwrap()
                .instructions_version(&id)
                .unwrap(),
            "an author needs the required version before the first submission"
        );
        assert_eq!(shown.lens.id, id);
        assert!(!shown.highlights.is_empty());
    }

    #[test]
    fn changed_instructions_are_shown_without_rewriting_the_saved_answer() {
        let fixture = LensFixture::new(&["a.rs"]);
        let answer = fixture.answer("overview", Aim::Pr, "Explain the change.");
        let mut catalog = fixture.catalog.read().unwrap();
        catalog
            .update(&answer.lens, None, Some("A different question."))
            .unwrap();
        fixture.catalog.write(&catalog).unwrap();

        let shown = ShowAnswer::new(fixture.answers.clone(), fixture.catalog.clone())
            .execute(&answer.lens, Aim::Pr)
            .unwrap();

        assert_ne!(
            shown.instructions_version, answer.prompt_hash,
            "the author must see the required version separately from the one already followed"
        );
        assert_eq!(shown.lens.prompt, "A different question.");
        assert_eq!(shown.answer, Some(answer.clone()));
        assert_eq!(
            fixture.answers.find(&answer.lens, &answer.target).unwrap(),
            Some(answer)
        );
    }
}
