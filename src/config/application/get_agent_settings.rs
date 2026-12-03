use super::AgentSettings;
use crate::agent::domain::AgentTarget;
use crate::config::domain::agents::Catalog;
use crate::error::Result;
use serde::Serialize;

#[derive(Clone)]
pub struct GetAgentSettings {
    pub(super) settings: AgentSettings,
}
impl GetAgentSettings {
    pub fn new(settings: AgentSettings) -> Self {
        Self { settings }
    }
    pub fn execute(&self) -> Result<AgentsView> {
        let providers = self.settings.store.providers()?;
        let providers = providers
            .into_iter()
            .map(|(id, p)| {
                let available = self.settings.runtime(&p).cli_available(&p);
                let mut catalog = self.settings.store.catalog(&id, &p)?;
                if available && catalog.models.is_empty() && catalog.diagnostic.is_none() {
                    self.settings.refresh(&id)?;
                    catalog = self.settings.store.catalog(&id, &p)?;
                }
                Ok(ProviderView {
                    id,
                    label: p.label.clone(),
                    harness: p.harness.name().into(),
                    available,
                    catalog,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let actions = self
            .settings
            .actions
            .iter()
            .map(|a| {
                let target = self.settings.store.target(a)?;
                let diagnostic = self
                    .settings
                    .resolve_target(&target)
                    .err()
                    .map(|e| e.to_string());
                Ok(ActionView {
                    id: a.id.into(),
                    label: a.label.into(),
                    target,
                    diagnostic,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(AgentsView { actions, providers })
    }
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AgentsView {
    pub actions: Vec<ActionView>,
    pub providers: Vec<ProviderView>,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ActionView {
    pub id: String,
    pub label: String,
    pub target: AgentTarget,
    pub diagnostic: Option<String>,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ProviderView {
    pub id: String,
    pub label: String,
    pub harness: String,
    pub available: bool,
    pub catalog: Catalog,
}
