use super::AgentSettings;
use crate::agent::domain::AgentDomain;
use crate::config::domain::agents::{Catalog, DomainSettings};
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
                    executable: p.executable.as_ref().map(|path| path.display().to_string()),
                    available,
                    catalog,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let domains = AgentDomain::ALL
            .into_iter()
            .map(|id| {
                Ok(DomainView {
                    id,
                    settings: self.settings.domain(id)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(AgentsView { domains, providers })
    }
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AgentsView {
    pub domains: Vec<DomainView>,
    pub providers: Vec<ProviderView>,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DomainView {
    pub id: AgentDomain,
    pub settings: DomainSettings,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ProviderView {
    pub id: String,
    pub label: String,
    pub harness: String,
    pub executable: Option<String>,
    pub available: bool,
    pub catalog: Catalog,
}
