use crate::error::{Error, Result};
use crate::lenses::application::ReviewBundle;
use crate::lenses::domain::{
    LensAnswerRepository, LensCatalog, LensGroup, LensTarget, ReviewDefinitions,
};
use crate::map::application::{Bundle, Import, ImportMap};
use std::collections::BTreeSet;
use std::sync::Arc;

pub struct ImportReport {
    map: ImportMap,
    definitions: Arc<dyn ReviewDefinitions>,
    answers: Arc<dyn LensAnswerRepository>,
}

impl ImportReport {
    pub fn new(
        map: ImportMap,
        definitions: Arc<dyn ReviewDefinitions>,
        answers: Arc<dyn LensAnswerRepository>,
    ) -> Self {
        Self {
            map,
            definitions,
            answers,
        }
    }
    pub fn execute(&self, raw: &str) -> Result<Import> {
        let bundle: ReviewBundle = serde_json::from_str(raw)?;
        Bundle::parse(raw)?;
        let catalog = LensCatalog::from_effective(&bundle.definitions)?;
        let mut keys = BTreeSet::new();
        for answer in &bundle.answers {
            let lens = catalog.require(&answer.lens)?.definition;
            answer.submission(answer.prompt_hash.clone()).validate()?;
            if !keys.insert(answer.seen_key()) {
                return Err(Error::msg(
                    "Duplicate answer in bundle. Export the complete report again.",
                ));
            }
            let target_valid = match (&answer.target, lens.group) {
                (LensTarget::Pr, LensGroup::Pr) => true,
                (LensTarget::Block { slug }, LensGroup::Block) => {
                    bundle.map.map.block(slug).is_some()
                }
                (LensTarget::File { path }, LensGroup::File) => {
                    answer.covers.iter().any(|file| &file.path == path)
                }
                _ => false,
            };
            if !target_valid {
                return Err(Error::msg(
                    "Answer target disagrees with the imported lens or map. Export the report again.",
                ));
            }
            if answer.reference_evidence.len() != answer.references.len()
                || answer
                    .reference_evidence
                    .iter()
                    .map(|e| &e.reference_id)
                    .collect::<BTreeSet<_>>()
                    .len()
                    != answer.reference_evidence.len()
            {
                return Err(Error::msg(
                    "Imported reference evidence is incomplete or duplicated.",
                ));
            }
            for reference in &answer.references {
                let evidence = answer
                    .reference_evidence
                    .iter()
                    .find(|e| e.reference_id == reference.id);
                let valid = evidence.is_some_and(|e| {
                    !e.blob.is_empty()
                        && match reference.target {
                            crate::lenses::domain::ReferenceTarget::Lines { .. } => {
                                e.range_hash.as_ref().is_some_and(|hash| !hash.is_empty())
                            }
                            crate::lenses::domain::ReferenceTarget::File { .. } => {
                                e.range_hash.is_none()
                            }
                        }
                });
                if !valid {
                    return Err(Error::msg(format!(
                        "Reference '{}' has incomplete source evidence. Export the report again.",
                        reference.id
                    )));
                }
                if !answer
                    .covers
                    .iter()
                    .any(|f| f.path == reference.target.path())
                    || !answer
                        .reference_evidence
                        .iter()
                        .any(|e| e.reference_id == reference.id)
                {
                    return Err(Error::msg(format!(
                        "Reference '{}' is missing source evidence. Export the report again.",
                        reference.id
                    )));
                }
            }
            for occurrence in &answer.highlights {
                if !lens
                    .highlights
                    .iter()
                    .any(|s| s.highlight_id == occurrence.highlight_id)
                {
                    return Err(Error::msg(
                        "Imported highlight was not selected by its lens.",
                    ));
                }
                let reference = answer
                    .references
                    .iter()
                    .find(|r| r.id == occurrence.reference_id)
                    .expect("validated reference");
                if !answer.represented_paths.contains(reference.target.path()) {
                    return Err(Error::msg("An imported highlight must represent its file."));
                }
            }
            for path in &answer.represented_paths {
                let allowed = match &answer.target {
                    LensTarget::Pr => answer.covers.iter().any(|file| &file.path == path),
                    LensTarget::Block { slug } => bundle.map.map.paths_in(slug).any(|p| p == path),
                    LensTarget::File { path: own } => own == path,
                };
                if !allowed || !answer.covers.iter().any(|f| &f.path == path) {
                    return Err(Error::msg(format!(
                        "Invalid represented path '{path}' in imported answer."
                    )));
                }
            }
        }
        let imported = self.map.execute(raw).map_err(|error| match error {
            Error::Map(_) => error,
            other => Error::msg(format!("Import may be incomplete (map): {other}. Correct the destination and run the same import again.")),
        })?;
        let incomplete = |stage: &str, error: Error| {
            Error::msg(format!(
                "Import may be incomplete ({stage}): {error}. Correct the destination and run the same import again."
            ))
        };
        self.definitions
            .save(&bundle.definitions)
            .map_err(|e| incomplete("review definitions", e))?;
        self.answers
            .replace(&bundle.answers)
            .map_err(|e| incomplete("answers", e))?;
        Ok(imported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::application::{Aim, ExportReport};
    use crate::map::application::ExportMap;
    use crate::map::domain::MapRepository;
    use crate::testing::{
        InMemoryLensAnswers, InMemoryMapRepository, InMemoryReviewDefinitions, LensFixture, slug,
    };

    #[test]
    fn importing_an_updated_report_replaces_the_answer_set_and_keeps_the_authors_evidence() {
        let fixture = LensFixture::new(&["a.rs"]);
        let mut bundle = exported(&fixture);
        bundle.answers[0].covers[0].blob = "authors-older-code".into();
        let maps = Arc::new(InMemoryMapRepository::new());
        let definitions = Arc::new(InMemoryReviewDefinitions::default());
        let answers = Arc::new(InMemoryLensAnswers::default());
        let import = ImportReport::new(
            ImportMap::new(fixture.scope.clone(), maps.clone()),
            definitions.clone(),
            answers.clone(),
        );
        import
            .execute(&serde_json::to_string(&bundle).unwrap())
            .unwrap();
        bundle.answers.truncate(1);

        import
            .execute(&serde_json::to_string(&bundle).unwrap())
            .unwrap();

        assert_eq!(
            answers.all().unwrap(),
            bundle.answers,
            "answers omitted by a later delivery must disappear without replacing the author's blobs"
        );
        assert_eq!(definitions.load().unwrap(), Some(bundle.definitions));
        assert!(
            maps.load_at(&bundle.map.map.generated_at)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn duplicate_answers_are_rejected_before_any_imported_state_is_written() {
        let fixture = LensFixture::new(&["a.rs"]);
        let mut bundle = exported(&fixture);
        bundle.answers.push(bundle.answers[0].clone());
        let maps = Arc::new(InMemoryMapRepository::new());
        let definitions = Arc::new(InMemoryReviewDefinitions::default());
        let answers = Arc::new(InMemoryLensAnswers::default());
        let import = ImportReport::new(
            ImportMap::new(fixture.scope.clone(), maps.clone()),
            definitions.clone(),
            answers.clone(),
        );

        let error = import
            .execute(&serde_json::to_string(&bundle).unwrap())
            .unwrap_err();

        assert!(
            error.to_string().contains("Duplicate answer"),
            "the malformed bundle must explain the duplicate: {error}"
        );
        assert!(maps.stored_shas().unwrap().is_empty());
        assert!(definitions.load().unwrap().is_none());
        assert!(answers.all().unwrap().is_empty());
    }

    #[test]
    fn a_foreign_base_preserves_the_previous_imported_definitions_and_answers() {
        let fixture = LensFixture::new(&["a.rs"]);
        let mut bundle = exported(&fixture);
        let maps = Arc::new(InMemoryMapRepository::new());
        let definitions = Arc::new(InMemoryReviewDefinitions::default());
        let answers = Arc::new(InMemoryLensAnswers::default());
        let import = ImportReport::new(
            ImportMap::new(fixture.scope.clone(), maps.clone()),
            definitions.clone(),
            answers.clone(),
        );
        import
            .execute(&serde_json::to_string(&bundle).unwrap())
            .unwrap();
        let before = answers.all().unwrap();
        let previous_definitions = definitions.load().unwrap();
        bundle.map.base = "another-base".into();
        bundle.answers.clear();
        bundle.definitions.lenses[0].prompt = "Different instructions".into();

        let error = import
            .execute(&serde_json::to_string(&bundle).unwrap())
            .unwrap_err();

        assert!(matches!(
            error,
            Error::Map(crate::map::domain::MapError::ForeignBase { .. })
        ));
        assert_eq!(
            answers.all().unwrap(),
            before,
            "a rejected comparison must not replace the report"
        );
        assert_eq!(definitions.load().unwrap(), previous_definitions);
        assert_eq!(maps.stored_shas().unwrap().len(), 1);
    }

    fn exported(fixture: &LensFixture) -> ReviewBundle {
        fixture.answer("overview", Aim::Pr, "The change.");
        fixture.answer("summary", Aim::Block(slug("core")), "The block.");
        let export = ExportReport::new(
            ExportMap::new(
                fixture.map.versions.clone(),
                fixture.scope.clone(),
                "project".into(),
            ),
            fixture.scope.clone(),
            fixture.catalog.clone(),
            fixture.answers.clone(),
        )
        .execute()
        .unwrap();
        let mut bundle: ReviewBundle = serde_json::from_str(&export.body).unwrap();
        // Import persists the version under a full commit ID, unlike the fixture's short labels.
        bundle.map.map.generated_at = "a".repeat(40);
        bundle.map.head = bundle.map.map.generated_at.clone();
        bundle
    }
}
