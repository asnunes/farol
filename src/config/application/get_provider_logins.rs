use super::AgentSettings;
use crate::agent::domain::Login;
use crate::error::Result;
use std::collections::BTreeMap;

/// Keep CLI checks off the path that reloads threads on every reply.
#[derive(Clone)]
pub struct GetProviderLogins(pub AgentSettings);

impl GetProviderLogins {
    pub fn execute(&self) -> Result<BTreeMap<String, Login>> {
        Ok(self
            .0
            .store
            .providers()?
            .into_iter()
            .filter_map(|(id, p)| {
                let runtime = self.0.runtime(&p);
                runtime.cli_available(&p).then(|| (id, runtime.login(&p)))
            })
            .collect())
    }
}
