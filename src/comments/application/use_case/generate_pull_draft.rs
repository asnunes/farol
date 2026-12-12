use std::sync::Arc;

use super::super::Dispatch;
use crate::comments::application::{ReviewModes, WritePullDraft, message};
use crate::comments::domain::{PullDraft, PullDraftStore};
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
    drafts: Arc<dyn PullDraftStore>,
}

impl GeneratePullDraft {
    pub fn new(
        dispatch: Dispatch,
        config: Arc<dyn ConfigRepository>,
        modes: ReviewModes,
        scope: ReviewScope,
        drafts: Arc<dyn PullDraftStore>,
    ) -> Self {
        Self {
            dispatch,
            config,
            modes,
            scope,
            drafts,
        }
    }

    pub fn execute(&self, recipient: Option<crate::agent::domain::Recipient>) -> Result<PullDraft> {
        let (dest, ticket) = self.dispatch.admit(
            crate::agent::domain::AgentDomain::PullRequest,
            None,
            recipient,
        )?;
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
            .ok_or_else(|| {
                crate::error::Error::msg("Choose an independent provider to generate the draft.")
            })?
            .receive()?;
        let draft: PullDraft = serde_json::from_str(&body)
            .map_err(|_| crate::error::Error::msg("The agent did not return a draft with a title and body. Generate it again or edit the fields."))?;
        WritePullDraft::new(self.drafts.clone()).execute(&draft.title, &draft.body)
    }
}
