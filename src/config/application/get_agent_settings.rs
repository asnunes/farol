use super::AgentSettings;
use crate::config::domain::agents::AgentConfiguration;
use crate::error::Result;

#[derive(Clone)]
pub struct GetAgentSettings {
    settings: AgentSettings,
}

impl GetAgentSettings {
    pub fn new(settings: AgentSettings) -> Self {
        Self { settings }
    }

    pub fn execute(&self) -> Result<AgentConfiguration> {
        self.settings.snapshot()
    }
}
