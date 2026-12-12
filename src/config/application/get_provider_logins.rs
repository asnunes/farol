use super::AgentSettings;
use crate::agent::domain::{Login, ProviderId};
use crate::error::Result;
use std::collections::BTreeMap;

/// Keep CLI checks off the path that reloads threads on every reply.
#[derive(Clone)]
pub struct GetProviderLogins {
    settings: AgentSettings,
}

impl GetProviderLogins {
    pub fn new(settings: AgentSettings) -> Self {
        Self { settings }
    }

    pub fn execute(&self) -> Result<BTreeMap<ProviderId, Login>> {
        Ok(self
            .settings
            .store
            .providers()?
            .into_iter()
            .filter_map(|(id, p)| {
                let runtime = self.settings.runtime(&p);
                runtime.cli_available(&p).then(|| (id, runtime.login(&p)))
            })
            .collect())
    }
}
