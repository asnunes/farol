use crate::agent::domain::AgentAddress;
use crate::error::Result;
use crate::review_sessions::domain::{SessionError, SessionLinks};
use std::sync::Arc;

#[derive(Clone)]
pub struct AttachAgent {
    links: Arc<dyn SessionLinks>,
}

impl AttachAgent {
    pub fn new(links: Arc<dyn SessionLinks>) -> Self {
        Self { links }
    }

    pub fn execute(&self, id: &str, agent: AgentAddress) -> Result<()> {
        if !self.links.replace_agent(id, agent) {
            return Err(SessionError::Closed.into());
        }
        Ok(())
    }
}
