use super::AgentSettings;
use crate::agent::domain::AgentDomain;
use crate::config::domain::agents::{AgentConfiguration, DomainSettings};
use crate::error::Result;

#[derive(Clone)]
pub struct SetAgentDomain {
    settings: AgentSettings,
}

impl SetAgentDomain {
    pub fn new(settings: AgentSettings) -> Self {
        Self { settings }
    }

    pub fn execute(
        &self,
        domain: AgentDomain,
        settings: DomainSettings,
    ) -> Result<AgentConfiguration> {
        let agents = &self.settings;
        let saved = agents.store.domain(domain)?;
        if let Some(id) = &settings.preferred
            && saved.preferred != settings.preferred
        {
            agents.provider(id)?;
        }
        for (id, options) in &settings.providers {
            if saved.providers.get(id) == Some(options) {
                continue;
            }
            agents.validate(id, options)?;
        }
        agents.store.save(domain, &settings)?;
        self.settings.snapshot()
    }
}
