use crate::diff::application::ReviewScope;
use crate::error::Result;
use crate::lenses::domain::{
    EffectiveCatalog, LensAnswer, LensAnswerRepository, LensCatalogRepository,
};
use crate::lenses::domain::{LensGroup, LensTarget};
use crate::map::application::{Bundle, Export, ExportMap};
use std::sync::Arc;

pub struct ExportReport {
    map: ExportMap,
    scope: ReviewScope,
    catalog: Arc<dyn LensCatalogRepository>,
    answers: Arc<dyn LensAnswerRepository>,
}

impl ExportReport {
    pub fn new(
        map: ExportMap,
        scope: ReviewScope,
        catalog: Arc<dyn LensCatalogRepository>,
        answers: Arc<dyn LensAnswerRepository>,
    ) -> Self {
        Self {
            map,
            scope,
            catalog,
            answers,
        }
    }
    pub fn execute(&self) -> Result<Export> {
        let export = self.map.execute()?;
        let map: Bundle = serde_json::from_str(&export.body)?;
        let scope = self.scope.get()?;
        let definitions = self.catalog.read()?.effective()?;
        let answers = self
            .answers
            .all()?
            .into_iter()
            .filter(|answer| {
                definitions.lenses.iter().any(|lens| {
                    lens.id == answer.lens
                        && match (&answer.target, lens.group) {
                            (LensTarget::Pr, LensGroup::Pr) => true,
                            (LensTarget::Block { slug }, LensGroup::Block) => {
                                map.map.block(slug).is_some()
                            }
                            (LensTarget::File { path }, LensGroup::File) => scope.contains(path),
                            _ => false,
                        }
                })
            })
            .collect();
        let bundle = ReviewBundle {
            map,
            definitions,
            answers,
        };
        Ok(Export {
            file: export.file,
            body: serde_json::to_string_pretty(&bundle)? + "\n",
        })
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ReviewBundle {
    #[serde(flatten)]
    pub map: Bundle,
    pub definitions: EffectiveCatalog,
    pub answers: Vec<LensAnswer>,
}
