//! A lens as the page draws it.

use serde::Serialize;

use crate::diff::domain::Side;
use crate::lenses::application::{LensReading, Lensed, covered_now};
use crate::lenses::domain::{Freshness, LensTarget};
use crate::map::application::ReviewSnapshot;
use crate::shared::short;

/// One lens on one target, and what it said.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LensView {
    pub id: String,
    /// What its section is called on the page, and what a thread on it is
    /// filed under. Made by the server, so the screen never builds it.
    pub key: String,
    pub title: String,
    pub state: LensState,
    pub text: String,
    /// The short commit it was written at.
    pub written_at: Option<String>,
    /// Files changed since it was written; zero when only its prompt did.
    pub changed: usize,
    /// The citations that can be followed, exactly as they appear in the text.
    pub citations: Vec<CitationView>,
    /// What it is written about, sent back to mark it seen.
    pub target: Option<LensTarget>,
    /// Marked as seen by the reader, for this very answer.
    pub seen: bool,
    /// Why the reader should see the file's code, when a file lens says so.
    pub open: Option<String>,
    pub content_version: Option<String>,
}

/// How a lens stands with the review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum LensState {
    /// Nothing written yet.
    Missing,
    Written,
    /// Written, and the code or the prompt moved since.
    Outdated,
}

impl LensView {
    /// The lenses on one target, each with the key its section goes by. The
    /// target is named once and both finds the lenses and keys them, so the
    /// two cannot be handed different ones.
    pub fn all(lenses: &LensReading, snapshot: &ReviewSnapshot, on: &LensTarget) -> Vec<Self> {
        lenses
            .on(on)
            .into_iter()
            .map(|l| Self::of(l, snapshot, on))
            .collect()
    }

    fn of(lensed: Lensed<'_>, snapshot: &ReviewSnapshot, on: &LensTarget) -> Self {
        let key = on.key(&lensed.lens.id);
        let Some((answer, freshness)) = lensed.answer else {
            return Self {
                id: lensed.lens.id.to_string(),
                key,
                title: lensed.lens.title.clone(),
                state: LensState::Missing,
                text: String::new(),
                written_at: None,
                changed: 0,
                citations: Vec::new(),
                target: None,
                seen: false,
                open: None,
                content_version: None,
            };
        };
        let (state, changed) = match freshness {
            Freshness::Written => (LensState::Written, 0),
            Freshness::Outdated { changed } => (LensState::Outdated, changed),
        };
        let block_files = match on {
            LensTarget::Block { .. } => covered_now(on, &snapshot.map, &snapshot.scope),
            _ => Vec::new(),
        };
        Self {
            id: lensed.lens.id.to_string(),
            key,
            title: lensed.lens.title.clone(),
            state,
            text: answer.text.clone(),
            written_at: Some(short(&answer.written_at)),
            changed,
            citations: answer
                .citations
                .iter()
                .filter(|c| c.linked)
                .map(|c| CitationView {
                    text: c.text.clone(),
                    path: c.path.clone(),
                    side: c.side,
                    from: c.from,
                    to: c.to,
                })
                .collect(),
            target: Some(answer.target.clone()),
            seen: snapshot.has_seen_answer(answer, &block_files),
            open: answer.open.clone(),
            content_version: Some(answer.read_version(&block_files)),
        }
    }
}

/// A place in the code the page can take the reader to.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CitationView {
    pub text: String,
    pub path: String,
    pub side: Side,
    pub from: u32,
    pub to: u32,
}
