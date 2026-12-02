use std::sync::Arc;

use super::super::Dispatch;
use crate::comments::application::{ReviewModes, WritePullDraft, message};
use crate::comments::domain::PullDraftStore;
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
    pub const ACTION: crate::config::domain::agents::AgentAction =
        crate::config::domain::agents::AgentAction {
            id: "pull.draft",
            label: "Draft a pull request",
        };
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

    pub fn execute(&self, recipient: Option<crate::agent::domain::Recipient>) -> Result<()> {
        let (dest, ticket) = self.dispatch.admit(&Self::ACTION, None, recipient)?;
        let origin = dest.origin_key().map(str::to_owned);
        let lease = ticket.start()?;

        let scope = self.scope.get()?;
        let config = self.config.read()?;
        let mode = self.modes.current()?.mode;
        if let Some(key) = &origin {
            self.drafts.set_waiting_origin(Some(key))?;
        }
        let reply = dest.request(|via| {
            message::pull_draft(
                &scope.branch,
                &scope.base_ref,
                mode,
                config.pull_request_instruction(),
                via,
            )
        });
        let reply = match reply {
            Ok(r) => r,
            Err(e) => {
                self.drafts.set_waiting_origin(None)?;
                return Err(e);
            }
        };
        if let Some(reply) = reply {
            self.drafts.set_waiting_origin(None)?;
            let body = reply.receive()?;
            let draft: crate::comments::domain::PullDraft = serde_json::from_str(&body)
                .map_err(|_| crate::error::Error::msg("The agent did not return a draft with a title and body. Generate it again or edit the fields."))?;
            WritePullDraft::new(self.drafts.clone()).execute(&draft.title, &draft.body)?;
        } else {
            let drafts = self.drafts.clone();
            lease.until(move || drafts.waiting_origin().is_ok_and(|key| key.is_none()));
        }
        Ok(())
    }
}
