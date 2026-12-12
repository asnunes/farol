use crate::agent::domain::RecipientOption;
use crate::comments::application::{AgentWork, Comments};
use crate::comments::domain::Found;
use crate::error::Result;

/// Reading local discussions must remain possible even without a delivery channel.
#[derive(Clone)]
pub struct GetThreads {
    comments: Comments,
    agents: AgentWork,
}

impl GetThreads {
    pub fn new(comments: Comments, agents: AgentWork) -> Self {
        Self { comments, agents }
    }
    pub fn execute(&self) -> Result<ThreadSnapshot> {
        Ok(ThreadSnapshot {
            found: self.comments.all()?,
            recipients: self.agents.recipients(),
        })
    }
}

pub struct ThreadSnapshot {
    pub found: Found,
    pub recipients: Vec<RecipientOption>,
}
