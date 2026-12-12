use crate::agent::domain::AgentDomain;
use crate::config::domain::agents::{AgentConfiguration, Catalog, DomainSettings};
use serde::Serialize;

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

impl From<AgentConfiguration> for AgentsView {
    fn from(settings: AgentConfiguration) -> Self {
        let providers = settings
            .providers
            .into_iter()
            .map(|entry| ProviderView {
                id: entry.id.as_str().to_string(),
                label: entry.provider.label,
                harness: entry.provider.harness.name().into(),
                executable: entry
                    .provider
                    .executable
                    .map(|path| path.display().to_string()),
                available: entry.available,
                catalog: entry.catalog,
            })
            .collect();
        let domains = settings
            .domains
            .into_iter()
            .map(|(id, settings)| DomainView { id, settings })
            .collect();
        Self { providers, domains }
    }
}
