use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{AgentError, ProviderId};
use crate::error::Result;
use serde::{Deserialize, Serialize};

pub trait ProviderRuntime: ProviderTurn {
    fn cli_available(&self, provider: &Provider) -> bool;
    fn login(&self, provider: &Provider) -> Login;
    fn discover_models(&self, provider: &Provider) -> Result<Vec<Model>>;
}

pub trait ProviderTurn: Send + Sync {
    fn run(
        &self,
        provider: &Provider,
        options: &ModelOptions,
        root: &Path,
        prompt: &str,
    ) -> Result<String>;
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum Login {
    SignedIn,
    SignedOut,
    Unknown,
}

impl Login {
    pub fn allows_requests(self) -> bool {
        self == Self::SignedIn
    }
}

/// Read-only provider choices. Delivery cannot edit global preferences.
pub trait ProviderDirectory: Send + Sync {
    fn choices(&self) -> Result<Vec<RecipientOption>>;
    fn select(&self, domain: AgentDomain, id: &ProviderId) -> Result<SelectedProvider>;
    fn restore(&self, id: &ProviderId, options: ModelOptions) -> Result<SelectedProvider>;
}

pub struct SelectedProvider {
    pub runtime: Arc<dyn ProviderTurn>,
    pub provider: Provider,
    pub id: ProviderId,
    pub options: ModelOptions,
}

#[derive(Clone)]
pub struct ProviderRuntimes {
    pub claude: Arc<dyn ProviderRuntime>,
    pub codex: Arc<dyn ProviderRuntime>,
}

impl ProviderRuntimes {
    pub fn for_harness(&self, harness: &Harness) -> &Arc<dyn ProviderRuntime> {
        match harness {
            Harness::ClaudeCode => &self.claude,
            Harness::Codex => &self.codex,
        }
    }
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
#[serde(rename_all = "camelCase", try_from = "RawModelOptions")]
pub struct ModelOptions {
    model: Option<String>,
    effort: Option<String>,
    manual: bool,
}

impl ModelOptions {
    pub fn new(
        model: Option<String>,
        effort: Option<String>,
        manual: bool,
    ) -> std::result::Result<Self, AgentError> {
        match model.as_deref() {
            Some(id)
                if id.is_empty()
                    || id.trim() != id
                    || id.starts_with('-')
                    || id.contains(char::is_control) =>
            {
                Err(AgentError::InvalidModel)
            }
            None if manual => Err(AgentError::MissingModel),
            _ => Ok(Self {
                model,
                effort,
                manual,
            }),
        }
    }
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }
    pub fn effort(&self) -> Option<&str> {
        self.effort.as_deref()
    }
    pub fn manual(&self) -> bool {
        self.manual
    }
}

impl TryFrom<RawModelOptions> for ModelOptions {
    type Error = AgentError;
    fn try_from(raw: RawModelOptions) -> std::result::Result<Self, Self::Error> {
        Self::new(raw.model, raw.effort, raw.manual)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum AgentTarget {
    Origin {},
    Independent {
        provider: ProviderId,
        options: ModelOptions,
    },
}

/// The recipient chosen for this send. Model options belong to the provider for which they were saved.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Recipient {
    Origin {},
    Independent { provider: ProviderId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum AgentDomain {
    Ask,
    PullRequest,
    ReviewComment,
}

impl AgentDomain {
    pub const ALL: [Self; 3] = [Self::Ask, Self::PullRequest, Self::ReviewComment];
    pub fn parse(id: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|domain| domain.id() == id)
            .ok_or_else(|| super::AgentError::UnknownDomain(id.into()).into())
    }

    pub fn allows_origin(self) -> bool {
        self == Self::Ask
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::PullRequest => "pull-request",
            Self::ReviewComment => "review-comment",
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
    pub domain: AgentDomain,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawModelOptions {
    model: Option<String>,
    effort: Option<String>,
    #[serde(default)]
    manual: bool,
}

#[cfg(test)]
mod tests {
    #[test]
    fn malformed_model_selection_is_rejected_at_input() {
        for invalid in [
            serde_json::json!({"manual":true}),
            serde_json::json!({"model":"--bad"}),
            serde_json::json!({"model":" "}),
        ] {
            assert!(serde_json::from_value::<super::ModelOptions>(invalid).is_err());
        }
    }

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
