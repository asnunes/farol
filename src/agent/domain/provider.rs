use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error::Result;
use serde::{Deserialize, Serialize};

pub trait ProviderRuntime: Send + Sync {
    fn available(&self, provider: &Provider) -> bool;
    fn inspect(&self, provider: &Provider) -> Result<Vec<Model>>;
    fn run(
        &self,
        provider: &Provider,
        options: &ModelOptions,
        root: &Path,
        prompt: &str,
    ) -> Result<String>;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Harness {
    ClaudeCode,
    Codex,
}

impl Harness {
    pub fn executable(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude",
            Self::Codex => "codex",
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
        }
    }
}

/// Launch configuration stays on the server, including environment credentials.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    pub harness: Harness,
    pub label: String,
    #[serde(default)]
    pub executable: Option<PathBuf>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelOptions {
    pub model: Option<String>,
    pub effort: Option<String>,
    #[serde(default)]
    pub manual: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum AgentTarget {
    Origin {},
    Independent {
        provider: String,
        options: ModelOptions,
    },
}

/// The recipient chosen for this send. Model options belong to the provider for which they were saved.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Recipient {
    Origin {},
    Independent { provider: String },
}

impl Recipient {
    pub fn for_send(self, saved: AgentTarget) -> AgentTarget {
        match (self, saved) {
            (Self::Origin {}, _) => AgentTarget::Origin {},
            (
                Self::Independent { provider },
                AgentTarget::Independent {
                    provider: configured,
                    options,
                },
            ) if provider == configured => AgentTarget::Independent { provider, options },
            (Self::Independent { provider }, _) => AgentTarget::Independent {
                provider,
                options: ModelOptions::default(),
            },
        }
    }
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RecipientOption {
    pub harness: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub default_for: Vec<String>,
    pub recipient: Recipient,
    pub label: String,
}

impl Default for AgentTarget {
    fn default() -> Self {
        Self::Origin {}
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Model {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub resolved_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub default_effort: Option<String>,
    #[serde(default)]
    pub provider_default: bool,
    pub id: String,
    pub label: String,
    pub efforts: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::AgentTarget;

    #[test]
    fn origin_settings_cannot_silently_override_the_live_session() {
        assert!(
            serde_json::from_value::<AgentTarget>(
                serde_json::json!({"kind":"origin","options":{"model":"other"}})
            )
            .is_err()
        );
    }
}
