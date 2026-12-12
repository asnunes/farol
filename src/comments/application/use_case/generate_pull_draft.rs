use std::sync::Arc;

use super::super::Dispatch;
use crate::agent::domain::{AgentDomain, AgentError, Recipient};
use crate::comments::application::{ReviewModes, WritePullDraft, message};
use crate::comments::domain::PullDraft;
use crate::config::domain::ConfigRepository;
use crate::diff::application::ReviewScope;
use crate::error::Result;

/// Generate an editable draft. Opening the pull request remains the reviewer's action.
#[derive(Clone)]
pub struct GeneratePullDraft {
    dispatch: Dispatch,
    config: Arc<dyn ConfigRepository>,
    modes: ReviewModes,
    scope: ReviewScope,
    writer: WritePullDraft,
}

impl GeneratePullDraft {
    pub fn new(
        dispatch: Dispatch,
        config: Arc<dyn ConfigRepository>,
        modes: ReviewModes,
        scope: ReviewScope,
        writer: WritePullDraft,
    ) -> Self {
        Self {
            dispatch,
            config,
            modes,
            scope,
            writer,
        }
    }

    pub fn execute(&self, recipient: Option<Recipient>) -> Result<PullDraft> {
        let (dest, ticket) = self
            .dispatch
            .admit(AgentDomain::PullRequest, None, recipient)?;
        let _lease = ticket.start()?;
        let scope = self.scope.get()?;
        let config = self.config.read()?;
        let mode = self.modes.current()?.mode;
        let body = dest
            .request(|_| {
                message::pull_draft(
                    &scope.branch,
                    &scope.base_ref,
                    mode,
                    config.pull_request_instruction(),
                )
            })?
            .ok_or(AgentError::IndependentRequired)?
            .receive()?;
        let draft = PullDraft::from_agent(&body)?;
        self.writer.execute(&draft.title, &draft.body)
    }
}
