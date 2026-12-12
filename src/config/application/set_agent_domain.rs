use super::{AgentsView, GetAgentSettings};
use crate::agent::domain::{AgentDomain, AgentTarget};
use crate::config::domain::agents::DomainSettings;
use crate::error::{Error, Result};

#[derive(Clone)]
pub struct SetAgentDomain(pub GetAgentSettings);

impl SetAgentDomain {
    pub fn execute(&self, id: &str, settings: DomainSettings) -> Result<AgentsView> {
        let domain = AgentDomain::ALL
            .into_iter()
            .find(|domain| domain.id() == id)
            .ok_or_else(|| Error::msg("Unknown agent domain. Choose a domain in Settings."))?;
        let agents = &self.0.settings;
        let saved = agents.domain(domain)?;
        if let Some(id) = &settings.preferred
            && saved.preferred != settings.preferred
        {
            agents.provider(id)?;
        }
        for (id, options) in &settings.providers {
            if saved.providers.get(id) == Some(options) {
                continue;
            }
            agents.resolve_target(&AgentTarget::Independent {
                provider: id.clone(),
                options: options.clone(),
            })?;
        }
        agents.store.save(domain, &settings)?;
        self.0.execute()
    }
}
