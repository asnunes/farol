use std::sync::Arc;

use crate::agent::domain::{AgentChannel, AgentError};
use crate::comments::application::{ReviewModes, WritePullDraft, message};
use crate::config::domain::ConfigRepository;
use crate::diff::application::ReviewScope;
use crate::error::Result;

/// Generate an editable draft. Opening the pull request remains the reviewer's action.
#[derive(Clone)]
pub struct GeneratePullDraft {
    channel: Option<Arc<dyn AgentChannel>>,
    config: Arc<dyn ConfigRepository>,
    modes: ReviewModes,
    scope: ReviewScope,
    write: WritePullDraft,
}

impl GeneratePullDraft {
    pub fn new(
        channel: Option<Arc<dyn AgentChannel>>,
        config: Arc<dyn ConfigRepository>,
        modes: ReviewModes,
        scope: ReviewScope,
        write: WritePullDraft,
    ) -> Self {
        Self {
            channel,
            config,
            modes,
            scope,
            write,
        }
    }

    pub fn execute(&self) -> Result<()> {
        let channel = self.channel.as_ref().ok_or(AgentError::NoSession)?;
        let scope = self.scope.get()?;
        let config = self.config.read()?;
        let mode = self.modes.current()?.mode;
        if let Some(reply) = channel.request(|via| {
            message::pull_draft(
                &scope.branch,
                &scope.base_ref,
                mode,
                config.pull_request_instruction(),
                via,
            )
        })? {
            let body = reply.receive()?;
            let draft: crate::comments::domain::PullDraft = serde_json::from_str(&body)
                .map_err(|_| crate::error::Error::msg("The agent did not return a draft with a title and body. Generate it again or edit the fields."))?;
            self.write.execute(&draft.title, &draft.body)?;
        }
        Ok(())
    }
}
