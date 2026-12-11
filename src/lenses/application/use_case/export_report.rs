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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::application::Aim;
    use crate::testing::{LensFixture, slug};

    #[test]
    fn export_includes_effective_definitions_and_only_answers_still_applicable_to_the_review() {
        let fixture = LensFixture::new(&["a.rs"]);
        let overview = fixture.answer("overview", Aim::Pr, "The change.");
        let summary = fixture.answer("summary", Aim::Block(slug("core")), "The block.");
        let risk = fixture.answer("risk", Aim::Pr, "A risk.");
        let mut old_block = summary.clone();
        old_block.target = LensTarget::Block {
            slug: slug("removed"),
        };
        fixture.answers.write(&old_block).unwrap();
        let mut old_file = overview.clone();
        old_file.lens = crate::lenses::domain::LensId::parse("tests").unwrap();
        old_file.target = LensTarget::File {
            path: "removed.rs".into(),
        };
        fixture.answers.write(&old_file).unwrap();
        let mut catalog = fixture.catalog.read().unwrap();
        catalog.switch(&risk.lens, false).unwrap();
        fixture.catalog.write(&catalog).unwrap();
        let export = ExportReport::new(
            ExportMap::new(
                fixture.map.versions.clone(),
                fixture.scope.clone(),
                "project".into(),
            ),
            fixture.scope.clone(),
            fixture.catalog.clone(),
            fixture.answers.clone(),
        );

        let delivered: ReviewBundle =
            serde_json::from_str(&export.execute().unwrap().body).unwrap();

        assert_eq!(delivered.definitions, catalog.effective().unwrap());
        assert_eq!(
            delivered.answers,
            vec![overview, summary],
            "disabled lenses and removed targets must not travel to the recipient"
        );
        assert_eq!(
            fixture.answers.all().unwrap().len(),
            5,
            "export filters its delivery without deleting saved answers"
        );
    }

    #[test]
    fn exporting_an_outdated_answer_preserves_its_original_code_evidence() {
        let fixture = LensFixture::new(&["a.rs"]);
        let mut answer = fixture.answer("overview", Aim::Pr, "Written against earlier code.");
        answer.covers[0].blob = "old-content".into();
        fixture.answers.write(&answer).unwrap();
        let export = ExportReport::new(
            ExportMap::new(
                fixture.map.versions.clone(),
                fixture.scope.clone(),
                "project".into(),
            ),
            fixture.scope.clone(),
            fixture.catalog.clone(),
            fixture.answers.clone(),
        );

        let delivered: ReviewBundle =
            serde_json::from_str(&export.execute().unwrap().body).unwrap();

        assert_eq!(
            delivered.answers,
            vec![answer],
            "export must not stamp old explanations with current file versions"
        );
    }
}
