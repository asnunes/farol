use super::AgentSettings;
use crate::agent::domain::ProviderId;
use crate::config::domain::agents::AgentConfiguration;
use crate::error::Result;
use std::path::PathBuf;

#[derive(Clone)]
pub struct SetProviderExecutable {
    settings: AgentSettings,
}

impl SetProviderExecutable {
    pub fn new(settings: AgentSettings) -> Self {
        Self { settings }
    }

    pub fn execute(&self, id: &ProviderId, path: Option<PathBuf>) -> Result<AgentConfiguration> {
        let settings = &self.settings;
        let mut provider = settings.provider(id)?;
        provider.executable = path;
        if !settings.runtime(&provider).cli_available(&provider) && provider.executable.is_some() {
            return Err(crate::config::domain::ConfigError::InvalidExecutable.into());
        }
        settings.store.set_executable(id, provider)?;
        self.settings.snapshot()
    }
}
