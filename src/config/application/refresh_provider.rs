use super::{AgentsView, GetAgentSettings};
use crate::error::Result;

#[derive(Clone)]
pub struct RefreshProvider(pub GetAgentSettings);
impl RefreshProvider {
    pub fn execute(&self, id: &str) -> Result<AgentsView> {
        self.0.settings.refresh(id)?;
        self.0.execute()
    }
}
