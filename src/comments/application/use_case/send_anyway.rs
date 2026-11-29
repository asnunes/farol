use crate::comments::application::{Comments, Dispatch};
use crate::comments::domain::Purpose;
use crate::error::Result;

/// Send a queued thread now, ahead of whatever the agent is still on: the
/// reviewer's call, made while it waits, when the one before it is taking too
/// long or went nowhere.
#[derive(Clone)]
pub struct SendAnyway {
    comments: Comments,
    dispatch: Dispatch,
}

impl SendAnyway {
    pub fn new(comments: Comments, dispatch: Dispatch) -> Self {
        Self { comments, dispatch }
    }

    /// What was asked when it was queued is what goes: an answer, or a pending
    /// comment with the reviewer's note for it.
    pub fn execute(&self, id: &str) -> Result<()> {
        let waiting = self.comments.get(id)?.conversation.waiting;
        let (purpose, note) = waiting
            .map(|waiting| (waiting.purpose, waiting.note))
            .unwrap_or((Purpose::Answer, None));
        self.dispatch.deliver(id, purpose, note.as_deref())
    }
}
