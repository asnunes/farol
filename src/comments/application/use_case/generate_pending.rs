use crate::comments::application::{Comments, Dispatch};
use crate::comments::domain::Purpose;
use crate::error::Result;

/// Independent generation follows the same write rules as a manual pending comment.
#[derive(Clone)]
pub struct GeneratePending {
    comments: Comments,
    dispatch: Dispatch,
}

impl GeneratePending {
    pub fn new(comments: Comments, dispatch: Dispatch) -> Self {
        Self { comments, dispatch }
    }

    /// `this_time` is the reviewer's note for this one comment, added after the
    /// instruction from Settings rather than in place of it, and kept with the
    /// thread while it waits its turn.
    pub fn execute(
        &self,
        id: &str,
        this_time: &str,
        recipient: Option<crate::agent::domain::Recipient>,
    ) -> Result<()> {
        // Refused before it can be queued: a thread off the diff could never
        // have its comment written.
        self.comments.live(id)?;
        let note = Some(this_time.trim().to_string()).filter(|note| !note.is_empty());
        self.dispatch.submit(id, Purpose::Pending, note, recipient)
    }
}

#[cfg(test)]
mod tests {
    use crate::comments::application::testing::World;

    #[test]
    fn an_original_session_alone_cannot_generate_a_pending_comment() {
        let world = World::ready();
        let thread = world.thread();
        let err = world
            .generate_pending()
            .execute(&thread.id, "shorter", None)
            .unwrap_err();
        assert!(err.to_string().contains("signed-in provider"));
        assert!(world.channel.sent().is_empty());
    }
}
