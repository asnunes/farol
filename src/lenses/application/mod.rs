//! What the CLI and the server call about lenses, and the reading of them the
//! screen is drawn from.

mod catalog_edits;
pub use catalog_edits::*;
mod reading;
mod use_case;

pub use reading::*;
pub use use_case::*;

use crate::diff::domain::{ReviewPath, Scope};
use crate::lenses::domain::{Covered, LensAnswer, LensTarget};
use crate::map::application::ReviewSnapshot;
use crate::map::domain::{ReviewMap, Slug};

/// Where an answer is being written, with the block or file already proven.
#[derive(Debug, Clone)]
pub enum Aim {
    Pr,
    Block(Slug),
    File(ReviewPath),
}

/// The files a target covers as the review stands: every file for the pull
/// request, a block's own, or the one file. Answers remember this set, and
/// the set moving is how an answer becomes Outdated.
pub(crate) fn covered_now(target: &LensTarget, map: &ReviewMap, scope: &Scope) -> Vec<Covered> {
    let in_scope = |path: &str| {
        scope.change(path).map(|change| Covered {
            path: change.path.clone(),
            blob: change.content_hash.clone(),
        })
    };
    let mut covered: Vec<Covered> = match target {
        LensTarget::Pr => scope
            .files
            .iter()
            .filter_map(|f| in_scope(&f.path))
            .collect(),
        LensTarget::Block { slug } => map.paths_in(slug).filter_map(in_scope).collect(),
        LensTarget::File { path } => in_scope(path).into_iter().collect(),
    };
    covered.sort();
    covered.dedup();
    covered
}

pub(crate) fn dependencies_now(
    answer: &LensAnswer,
    map: &ReviewMap,
    scope: &Scope,
) -> Vec<Covered> {
    let mut files = covered_now(&answer.target, map, scope);
    for reference in &answer.references {
        if let Some(file) = scope.change(reference.target.path()) {
            files.push(Covered {
                path: file.path.clone(),
                blob: file.content_hash.clone(),
            });
        }
    }
    files.sort();
    files.dedup();
    files
}

pub(crate) fn reading_files(answer: &LensAnswer, map: &ReviewMap, scope: &Scope) -> Vec<Covered> {
    if matches!(answer.target, LensTarget::Block { .. }) {
        return covered_now(&answer.target, map, scope);
    }
    scope
        .files
        .iter()
        .filter(|f| answer.represented_paths.contains(&f.path))
        .map(|f| Covered {
            path: f.path.clone(),
            blob: f.content_hash.clone(),
        })
        .collect()
}

impl ReviewSnapshot {
    pub(crate) fn has_seen_answer(&self, answer: &LensAnswer, block_files: &[Covered]) -> bool {
        let key = answer.seen_key();
        self.progress.has_seen(&key, &answer.fingerprint())
            && block_files
                .iter()
                .all(|file| self.progress.saw_file(&key, &file.path, &file.blob))
    }
}

mod reference_evidence;
pub use reference_evidence::*;

mod review_configuration;
pub use review_configuration::*;
