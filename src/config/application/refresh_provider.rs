use super::AgentSettings;
use crate::agent::domain::ProviderId;
use crate::config::domain::agents::AgentConfiguration;
use crate::error::Result;

#[derive(Clone)]
pub struct RefreshProvider {
    settings: AgentSettings,
}
impl RefreshProvider {
    pub fn new(settings: AgentSettings) -> Self {
        Self { settings }
    }

    pub fn execute(&self, id: &ProviderId) -> Result<AgentConfiguration> {
        self.settings.refresh(id)?;
        self.settings.snapshot()
    }
}
