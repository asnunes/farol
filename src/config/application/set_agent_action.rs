use super::{AgentsView, GetAgentSettings};
use crate::agent::domain::AgentTarget;
use crate::error::{Error, Result};

#[derive(Clone)]
pub struct SetAgentAction(pub GetAgentSettings);
impl SetAgentAction {
    pub fn execute(&self, id: &str, target: AgentTarget) -> Result<AgentsView> {
        let action = self
            .0
            .settings
            .actions
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| Error::msg("Unknown agent action."))?;
        self.0.settings.resolve_target(&target)?;
        self.0.settings.store.save(action, &target)?;
        self.0.execute()
    }
}
