use super::{HighlightId, LensError, LensId};
use crate::diff::domain::Side;
use crate::error::Result;
use pulldown_cmark::{Event, Parser, Tag};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnswerSubmission {
    pub instructions_version: String,
    pub text: String,
    pub references: Vec<Reference>,
    pub highlights: Vec<HighlightOccurrence>,
    pub represented_paths: BTreeSet<String>,
}

impl AnswerSubmission {
    pub fn validate(&self) -> Result<()> {
        let reject = |reason: String| LensError::Configuration(reason);
        let mut ids = BTreeSet::new();
        for reference in &self.references {
            if !ids.insert(reference.id.as_str()) {
                return Err(reject(format!(
                    "duplicate reference '{}'. Give each mention its own ID.",
                    reference.id
                ))
                .into());
            }
            if let ReferenceTarget::Lines { from, to, .. } = reference.target {
                crate::map::domain::LineRange::new(from, to)?;
            } else if reference.display == ReferenceDisplay::Excerpt {
                return Err(reject(format!("reference '{}': an excerpt needs a line range. Use a file link or specify lines.", reference.id)).into());
            }
        }
        let mut anchors = BTreeSet::new();
        for event in Parser::new(&self.text) {
            if let Event::Start(Tag::Link { dest_url, .. }) = event
                && let Some(id) = dest_url.strip_prefix("ref:")
                && (!ids.contains(id) || !anchors.insert(id.to_string()))
            {
                return Err(reject(format!("reference '{id}' is undeclared or used twice. Declare one reference per Markdown mention.")).into());
            }
        }
        if ids.iter().any(|id| !anchors.contains(*id)) {
            return Err(reject("Every declared reference must occur in a Markdown link, such as [condition](ref:condition).".into()).into());
        }
        let mut highlighted = BTreeSet::new();
        for occurrence in &self.highlights {
            if !ids.contains(occurrence.reference_id.as_str()) {
                return Err(reject(format!(
                    "highlight references unknown '{}'. Declare and cite that reference.",
                    occurrence.reference_id
                ))
                .into());
            }
            if !highlighted.insert(&occurrence.reference_id) {
                return Err(reject(format!("reference '{}' has multiple highlights. Use another reference ID for the second mention.", occurrence.reference_id)).into());
            }
            if occurrence.reason.trim().is_empty() {
                return Err(
                    reject("A highlight needs a concrete reason. Fill in reason.".into()).into(),
                );
            }
        }
        if self.text.trim().is_empty()
            && (!self.references.is_empty()
                || !self.highlights.is_empty()
                || !self.represented_paths.is_empty())
        {
            return Err(reject("An empty answer cannot contain references, highlights or represented paths. Clear those fields.".into()).into());
        }
        Ok(())
    }

    pub fn visible_text(&self) -> String {
        Parser::new(&self.text)
            .filter_map(|e| match e {
                Event::Text(t) | Event::Code(t) => Some(t.to_string()),
                _ => None,
            })
            .chain(self.highlights.iter().map(|h| h.reason.clone()))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub id: ReferenceId,
    pub target: ReferenceTarget,
    pub display: ReferenceDisplay,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum ReferenceTarget {
    File {
        path: String,
    },
    Lines {
        path: String,
        side: Side,
        from: u32,
        to: u32,
    },
}

impl ReferenceTarget {
    pub fn path(&self) -> &str {
        match self {
            Self::File { path } | Self::Lines { path, .. } => path,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum ReferenceDisplay {
    Link,
    Excerpt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HighlightOccurrence {
    pub reference_id: ReferenceId,
    pub highlight_id: HighlightId,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceEvidence {
    pub reference_id: ReferenceId,
    pub blob: String,
    pub range_hash: Option<String>,
}

/// An occurrence-local name; it cannot be confused with a configured lens ID.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ReferenceId(LensId);

impl ReferenceId {
    pub fn parse(raw: &str) -> std::result::Result<Self, LensError> {
        LensId::parse(raw).map(Self).map_err(|_| LensError::Configuration(format!("invalid reference id '{raw}'. Use lowercase letters, digits and dashes, then cite it with [label](ref:id).")))
    }
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}
impl std::fmt::Display for ReferenceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl TryFrom<String> for ReferenceId {
    type Error = LensError;
    fn try_from(raw: String) -> std::result::Result<Self, Self::Error> {
        Self::parse(&raw)
    }
}
impl From<ReferenceId> for String {
    fn from(id: ReferenceId) -> Self {
        id.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_examples_are_not_reference_anchors() {
        let mut input = crate::testing::submission(
            "overview",
            "```md\n[example](ref:missing)\n```\n\n`[also](ref:missing)`",
        );
        input.validate().unwrap();
        input.text.push_str("\n\n[real](ref:missing)");
        assert!(input.validate().is_err());
    }

    #[test]
    fn launch_cannot_override_configured_disclosure() {
        let input = serde_json::json!({"instructionsVersion":"v", "text":"x", "references":[], "highlights":[], "representedPaths":[], "collapsed":false});
        assert!(serde_json::from_value::<AnswerSubmission>(input).is_err());
    }
}
