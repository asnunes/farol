use std::sync::Arc;

use crate::diff::application::{FileDiffs, ReviewScope};
use crate::error::Result;
use crate::lenses::application::{Aim, covered_now};
use crate::lenses::domain::{
    AnswerSubmission, Covered, LensAnswer, LensAnswerRepository, LensCatalogRepository, LensError,
    LensGroup, LensId, LensTarget, ReferenceTarget,
};
use crate::map::application::MapVersions;
use crate::map::domain::MapError;

/// Write what a lens says about its target, replacing what it said before.
///
/// Everything an answer needs to be held to later is recorded here, once: the
/// files it covers as they are now, the prompt it followed, and the citations
/// it makes, each checked against the review. A citation of a line that does
/// not exist is refused, because an answer pointing at code that is not there
/// is the one mistake the reader cannot catch from the screen.
#[derive(Clone)]
pub struct WriteAnswer {
    catalog: Arc<dyn LensCatalogRepository>,
    answers: Arc<dyn LensAnswerRepository>,
    scope: ReviewScope,
    diffs: FileDiffs,
    versions: MapVersions,
}

impl WriteAnswer {
    pub fn new(
        catalog: Arc<dyn LensCatalogRepository>,
        answers: Arc<dyn LensAnswerRepository>,
        scope: ReviewScope,
        diffs: FileDiffs,
        versions: MapVersions,
    ) -> Self {
        Self {
            catalog,
            answers,
            scope,
            diffs,
            versions,
        }
    }

    pub fn execute(&self, id: &LensId, aim: Aim, mut said: AnswerSubmission) -> Result<LensAnswer> {
        said.validate()?;
        let catalog = self.catalog.read()?;
        catalog.effective()?;
        let entry = catalog.require(id)?;
        if !entry.enabled {
            return Err(LensError::Configuration(format!(
                "lens '{id}' is disabled. Choose an enabled lens or run farol lens enable {id}."
            ))
            .into());
        }
        let lens = entry.definition;
        let instructions = catalog.instructions_version(id)?;
        if said.instructions_version != instructions {
            return Err(LensError::Configuration(format!("instructionsVersion is outdated for '{id}'. Run farol lens pending or farol lens show to obtain {instructions} and review the current prompts.")).into());
        }
        let map = self.versions.require_current()?;
        let target = match (lens.group, aim) {
            (LensGroup::Pr, Aim::Pr) => LensTarget::Pr,
            (LensGroup::Block, Aim::Block(slug)) => {
                if map.block(&slug).is_none() {
                    return Err(MapError::UnknownBlock {
                        slug: slug.to_string(),
                        existing: map.slugs(),
                    }
                    .into());
                }
                LensTarget::Block { slug }
            }
            (LensGroup::File, Aim::File(path)) => LensTarget::File {
                path: path.as_str().to_string(),
            },
            (group, _) => return Err(wrong_target(id, group).into()),
        };
        self.shorter_than_the_change(id, &target, &said.visible_text())?;
        for occurrence in &said.highlights {
            if !lens
                .highlights
                .iter()
                .any(|selection| selection.highlight_id == occurrence.highlight_id)
            {
                return Err(LensError::Configuration(format!("highlight '{}' is not selected by lens '{id}'. Choose one from farol lens list or configure the selection.", occurrence.highlight_id)).into());
            }
            let reference = said
                .references
                .iter()
                .find(|r| r.id == occurrence.reference_id)
                .expect("validated occurrence");
            said.represented_paths
                .insert(reference.target.path().to_string());
        }
        if let LensTarget::File { path } = &target
            && !said.text.trim().is_empty()
        {
            said.represented_paths.insert(path.clone());
        }
        for path in &said.represented_paths {
            self.scope.path(path)?;
            let allowed = match &target {
                LensTarget::Pr => true,
                LensTarget::Block { slug } => map.paths_in(slug).any(|p| p == path),
                LensTarget::File { path: own } => own == path,
            };
            if !allowed {
                return Err(LensError::Configuration(format!("representedPaths: '{path}' is outside this lens target. Cite it as support or explain it in its own block.")).into());
            }
            if target.path() != Some(path)
                && !said.references.iter().any(|r| r.target.path() == path)
            {
                return Err(LensError::Configuration(format!(
                    "representedPaths: '{path}' needs a reference in the explanation."
                ))
                .into());
            }
        }
        if let Some(there) = self.answers.find(id, &target)?
            && there.target != target
        {
            return Err(LensError::Collision {
                written: there.target.to_string(),
                asked: target.to_string(),
            }
            .into());
        }
        let scope = self.scope.get()?;
        let reader = crate::lenses::application::ReferenceEvidenceReader::new(
            self.scope.clone(),
            self.diffs.clone(),
        );
        let evidence = said
            .references
            .iter()
            .map(|r| reader.read(r))
            .collect::<Result<Vec<_>>>()?;
        let mut covers = covered_now(&target, &map, scope);
        for reference in &said.references {
            let path = reference.target.path();
            let file = scope.change(path).expect("validated reference");
            covers.push(Covered {
                path: path.into(),
                blob: file.content_hash.clone(),
            });
        }
        covers.sort();
        covers.dedup();
        let answer = LensAnswer {
            lens: lens.id.clone(),
            covers,
            target,

            text: said.text,
            written_at: scope.head_sha.clone(),
            prompt_hash: instructions,
            references: said.references,
            highlights: said.highlights,
            represented_paths: said.represented_paths,
            reference_evidence: evidence,
        };
        self.answers.write(&answer)?;
        Ok(answer)
    }

    /// A file lens that takes longer to read than the change it is about has
    /// failed at the one thing it is for, so it is refused; written empty, it
    /// leaves the file showing its code. Only the changed lines count, and
    /// only when the diff prints some: a binary file has nothing to compare.
    fn shorter_than_the_change(&self, id: &LensId, target: &LensTarget, text: &str) -> Result<()> {
        let LensTarget::File { path } = target else {
            return Ok(());
        };
        let said = text
            .lines()
            .map(|l| l.trim().chars().count())
            .sum::<usize>();
        if said == 0 {
            return Ok(());
        }
        match self.diffs.of(path).ok().and_then(|d| d.changed_chars()) {
            Some(change) if said > change => Err(LensError::LongerThanTheChange {
                id: id.to_string(),
                said,
                change,
            }
            .into()),
            _ => Ok(()),
        }
    }

    pub fn keep(
        &self,
        id: &LensId,
        aim: Aim,
        answer: &LensAnswer,
        instructions_version: String,
    ) -> Result<LensAnswer> {
        let reader = crate::lenses::application::ReferenceEvidenceReader::new(
            self.scope.clone(),
            self.diffs.clone(),
        );
        for reference in &answer.references {
            if !matches!(reference.target, ReferenceTarget::Lines { .. }) {
                continue;
            }
            let current = reader.read(reference)?;
            let original = answer
                .reference_evidence
                .iter()
                .find(|e| e.reference_id == reference.id);
            if original.and_then(|e| e.range_hash.as_ref()) != current.range_hash.as_ref() {
                return Err(LensError::Configuration(format!("reference '{}' now contains different code. Review its coordinates and submit a revised answer with farol lens write.", reference.id)).into());
            }
        }
        self.execute(id, aim, answer.submission(instructions_version))
    }
}

fn wrong_target(id: &LensId, group: LensGroup) -> LensError {
    let (wants, hint) = match group {
        LensGroup::Pr => ("once for the pull request", "Drop --block and --file."),
        LensGroup::Block => (
            "once per block",
            "Pass --block <slug>; farol map show lists the blocks.",
        ),
        LensGroup::File => (
            "once per file",
            "Pass --file <path>; farol scope lists the files.",
        ),
    };
    LensError::WrongTarget {
        id: id.to_string(),
        wants,
        hint,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{InMemoryLensAnswers, InMemoryLensCatalog, slug, with_block};

    fn setup() -> (WriteAnswer, Arc<InMemoryLensAnswers>, ReviewScope) {
        let (svc, scope) = with_block(&["a.rs", "b.rs"]);
        let source = Arc::new(
            crate::testing::FakeDiffSource::with_paths(&["a.rs", "b.rs"])
                .with_line_count("a.rs", 100)
                .with_line_count("b.rs", 100),
        );
        let answers = Arc::new(InMemoryLensAnswers::default());
        let write = WriteAnswer::new(
            Arc::new(InMemoryLensCatalog::default()),
            answers.clone(),
            scope.clone(),
            FileDiffs::new(source),
            svc.versions,
        );
        (write, answers, scope)
    }

    fn id(raw: &str) -> LensId {
        LensId::parse(raw).unwrap()
    }

    #[test]
    fn outdated_instructions_cannot_replace_an_answer() {
        let (write, answers, _) = setup();
        let good = crate::testing::submission("overview", "Original explanation.");
        write
            .execute(&id("overview"), Aim::Pr, good.clone())
            .unwrap();
        let mut stale = good;
        stale.instructions_version = "old".into();
        stale.text = "Stale draft".into();
        assert!(
            write
                .execute(&id("overview"), Aim::Pr, stale)
                .unwrap_err()
                .to_string()
                .contains("instructionsVersion")
        );
        assert_eq!(
            answers
                .find(&id("overview"), &LensTarget::Pr)
                .unwrap()
                .unwrap()
                .text,
            "Original explanation."
        );
    }

    #[test]
    fn highlighted_references_are_represented_and_support_remains_optional() {
        let (write, _, _) = setup();
        let mut input = crate::testing::submission(
            "summary",
            "The [rule](ref:rule) uses [support](ref:support).",
        );
        input.references = vec![
            crate::lenses::domain::Reference {
                id: crate::lenses::domain::ReferenceId::parse("rule").unwrap(),
                target: ReferenceTarget::File {
                    path: "a.rs".into(),
                },
                display: crate::lenses::domain::ReferenceDisplay::Link,
            },
            crate::lenses::domain::Reference {
                id: crate::lenses::domain::ReferenceId::parse("support").unwrap(),
                target: ReferenceTarget::File {
                    path: "b.rs".into(),
                },
                display: crate::lenses::domain::ReferenceDisplay::Link,
            },
        ];
        input
            .highlights
            .push(crate::lenses::domain::HighlightOccurrence {
                reference_id: crate::lenses::domain::ReferenceId::parse("rule").unwrap(),
                highlight_id: crate::lenses::domain::HighlightId::parse("focus").unwrap(),
                reason: "The rule lives here.".into(),
            });
        let answer = write
            .execute(&id("summary"), Aim::Block(slug("core")), input)
            .unwrap();
        assert_eq!(
            answer.represented_paths,
            ["a.rs".to_string()].into(),
            "a supporting link does not grant reading credit"
        );
        assert_eq!(answer.covers.len(), 2, "both files affect freshness");
    }

    #[test]
    fn an_unselected_highlight_and_an_orphan_anchor_are_rejected() {
        let (write, _, _) = setup();
        let mut input = crate::testing::submission("overview", "See [rule](ref:rule).");
        assert!(
            write
                .execute(&id("overview"), Aim::Pr, input.clone())
                .is_err()
        );
        input.references.push(crate::lenses::domain::Reference {
            id: crate::lenses::domain::ReferenceId::parse("rule").unwrap(),
            target: ReferenceTarget::File {
                path: "a.rs".into(),
            },
            display: crate::lenses::domain::ReferenceDisplay::Link,
        });
        input
            .highlights
            .push(crate::lenses::domain::HighlightOccurrence {
                reference_id: crate::lenses::domain::ReferenceId::parse("rule").unwrap(),
                highlight_id: crate::lenses::domain::HighlightId::parse("focus").unwrap(),
                reason: "Rule".into(),
            });
        assert!(
            write
                .execute(&id("overview"), Aim::Pr, input)
                .unwrap_err()
                .to_string()
                .contains("not selected")
        );
    }
}
