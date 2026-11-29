use crate::comments::application::Dispatch;
use crate::error::Result;

/// Move the queue on: the next queued thread goes once the agent owes nothing.
///
/// Asked whenever a thread changes, which is how the agent answering, closing
/// or writing a pending comment reaches the server.
#[derive(Clone)]
pub struct AdvanceQueue {
    dispatch: Dispatch,
}

impl AdvanceQueue {
    pub fn new(dispatch: Dispatch) -> Self {
        Self { dispatch }
    }

    /// The thread that went, or none.
    pub fn execute(&self) -> Result<Option<String>> {
        self.dispatch.advance()
    }
}
