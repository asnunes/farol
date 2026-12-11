use serde::{Deserialize, Serialize};

use super::{LensError, LensId};

/// Shared criteria and initial disclosure; a lens only adds instructions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HighlightDefinition {
    pub id: HighlightId,
    pub title: String,
    pub prompt: String,
    pub collapsed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct HighlightSelection {
    pub highlight_id: HighlightId,
    pub additional_prompt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, type = "string"))]
pub struct HighlightId(LensId);

impl HighlightId {
    pub fn parse(raw: &str) -> Result<Self, LensError> {
        LensId::parse(raw).map(Self).map_err(|_| LensError::Configuration(format!(
            "invalid highlight id '{raw}'. Use lowercase letters, digits and dashes. Run farol highlight list."
        )))
    }

    pub fn from_title(title: &str) -> Self {
        Self(LensId::from_title(title))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl std::fmt::Display for HighlightId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl TryFrom<String> for HighlightId {
    type Error = LensError;
    fn try_from(raw: String) -> Result<Self, Self::Error> {
        Self::parse(&raw)
    }
}

impl From<HighlightId> for String {
    fn from(id: HighlightId) -> Self {
        id.to_string()
    }
}

pub(super) fn shipped_highlights() -> Vec<HighlightDefinition> {
    [
        ("focus", "Focus", "Identify the code that determines the behavior being explained. Say what the reviewer should inspect and why it matters."),
        ("smell", "Smell", "Identify an implementation concern that deserves attention, such as duplicated rules, hidden coupling or a responsibility in the wrong layer. Explain its concrete consequence."),
    ].into_iter().map(|(id, title, prompt)| HighlightDefinition {
        id: HighlightId::parse(id).expect("valid shipped highlight"),
        title: title.into(), prompt: prompt.into(), collapsed: false,
    }).collect()
}
