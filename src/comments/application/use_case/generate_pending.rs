use crate::comments::application::{Comments, Dispatch};
use crate::comments::domain::Purpose;
use crate::error::Result;

/// Ask the agent to write a thread's comment for the pull request: now if it
/// is free, or queued behind what it is on.
///
/// Captured replies and CLI writes both go through the pending review's write rules.
#[derive(Clone)]
pub struct GeneratePending {
    comments: Comments,
    dispatch: Dispatch,
}

impl GeneratePending {
    pub const ACTION: crate::config::domain::agents::AgentAction =
        crate::config::domain::agents::AgentAction {
            id: "thread.pending",
            label: "Draft a pending comment",
        };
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
    use crate::comments::domain::{Author, Purpose};

    #[test]
    fn the_agent_is_asked_for_a_pending_comment_and_the_thread_waits_for_one() {
        let world = World::ready();
        let thread = world.thread();

        world
            .generate_pending()
            .execute(&thread.id, "", None)
            .unwrap();

        let sent = &world.channel.sent()[0];
        assert!(
            sent.contains(&format!("farol pending write {}", thread.id)),
            "{sent}"
        );
        assert!(
            sent.contains("kindly and briefly"),
            "the instruction from Settings: {sent}"
        );
        let waiting = world.comments.get(&thread.id).unwrap().conversation.waiting;
        assert_eq!(waiting.map(|w| w.purpose), Some(Purpose::Pending));
    }

    #[test]
    fn a_regenerate_shows_the_agent_what_it_replaces() {
        let world = World::ready();
        let thread = world.thread();
        world
            .write_pending()
            .execute(
                &thread.id,
                "Rename it.",
                Author::Agent("Claude Code".into()),
            )
            .unwrap();

        world
            .generate_pending()
            .execute(&thread.id, "shorter", None)
            .unwrap();

        let sent = &world.channel.sent()[0];
        assert!(
            sent.contains("It replaces this pending comment:\n\nRename it."),
            "{sent}"
        );
        assert!(sent.contains("For this one: shorter"), "{sent}");
    }
}
