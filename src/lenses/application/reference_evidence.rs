use crate::diff::application::{FileDiffs, ReviewScope};
use crate::diff::domain::Side;
use crate::error::Result;
use crate::lenses::domain::{
    LensError, Reference, ReferenceEvidence, ReferenceTarget, stable_hash,
};

/// Uses the same hunks and unchanged-gap mapping that the diff reader uses.
#[derive(Clone)]
pub struct ReferenceEvidenceReader {
    scope: ReviewScope,
    diffs: FileDiffs,
}

impl ReferenceEvidenceReader {
    pub fn new(scope: ReviewScope, diffs: FileDiffs) -> Self {
        Self { scope, diffs }
    }

    pub fn read(&self, reference: &Reference) -> Result<ReferenceEvidence> {
        let path = reference.target.path();
        self.scope.path(path)?;
        let mut blob = self
            .scope
            .get()?
            .change(path)
            .expect("proven scope path")
            .content_hash
            .clone();
        if let ReferenceTarget::Lines { side, .. } = reference.target {
            blob = self.diffs.side_hash(path, side)?.ok_or_else(|| {
                LensError::Configuration(format!(
                    "reference '{}' has no {side} side. Use an existing side or a file link.",
                    reference.id
                ))
            })?;
        }
        let range_hash = match reference.target {
            ReferenceTarget::File { .. } => None,
            ReferenceTarget::Lines { side, from, to, .. } => {
                Some(stable_hash(&self.lines(path, side, from, to)?.join("\n")))
            }
        };
        Ok(ReferenceEvidence {
            reference_id: reference.id.clone(),
            blob,
            range_hash,
        })
    }

    pub fn matches(&self, answer: &crate::lenses::domain::LensAnswer) -> bool {
        answer.references.iter().all(|reference| {
            self.read(reference).ok().is_some_and(|now| {
                answer.reference_evidence.iter().any(|was| {
                    was.reference_id == now.reference_id
                        && was.blob == now.blob
                        && was.range_hash == now.range_hash
                })
            })
        })
    }

    pub fn lines(&self, path: &str, side: Side, from: u32, to: u32) -> Result<Vec<String>> {
        crate::map::domain::LineRange::new(from, to)?;
        let diff = self.diffs.of(path)?;
        let refuse = || {
            LensError::Configuration(format!(
                "cannot verify {path}:{from}-{to} ({side}). Cite existing text lines or use a file link."
            ))
        };
        if diff.binary {
            return Err(refuse().into());
        }
        let count = match side {
            Side::New => i64::from(diff.line_count),
            Side::Old => {
                i64::from(diff.line_count) - diff.hunks.iter().map(|h| h.delta()).sum::<i64>()
            }
        };
        if i64::from(to) > count {
            return Err(refuse().into());
        }
        let mut lines = Vec::new();
        for number in from..=to {
            let visible = diff
                .hunks
                .iter()
                .flat_map(|h| &h.lines)
                .find(|line| match side {
                    Side::Old => line.old_number == Some(number),
                    Side::New => line.new_number == Some(number),
                });
            let text = if let Some(line) = visible {
                line.content.clone()
            } else {
                let shift = if side == Side::Old {
                    diff.hunks
                        .iter()
                        .filter(|h| h.old_start.saturating_add(h.old_lines) <= number)
                        .map(|h| h.delta())
                        .sum::<i64>()
                } else {
                    0
                };
                let new_number = u32::try_from(i64::from(number) + shift).map_err(|_| refuse())?;
                self.scope
                    .lines(path, new_number, new_number)?
                    .into_iter()
                    .next()
                    .ok_or_else(refuse)?
            };
            lines.push(text.trim_end_matches('\r').to_string());
        }
        Ok(lines)
    }
}
