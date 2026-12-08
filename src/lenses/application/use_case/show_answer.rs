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
