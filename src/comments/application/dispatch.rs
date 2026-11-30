//! Handing threads to the agent one at a time.

use std::sync::Arc;

use crate::agent::domain::{AgentChannel, AgentError};
use crate::comments::application::{Comments, ReviewModes, message};
use crate::comments::domain::{PendingReview, Purpose, RemoteState};
use crate::config::domain::ConfigRepository;
use crate::error::Result;

/// A **service**: what every request to the agent goes through, so a second
/// one never lands in the middle of the first.
///
/// While the agent owes something on a thread, a new request is queued on its
/// own thread instead of sent; when that thread is answered, the queue moves
/// on. The queue is the threads themselves, marked queued, so it outlives the
/// server and the page draws it like any other state.
#[derive(Clone)]
pub struct Dispatch {
    comments: Comments,
    channel: Option<Arc<dyn AgentChannel>>,
    config: Arc<dyn ConfigRepository>,
    modes: ReviewModes,
    publisher: Arc<dyn PendingReview>,
}

impl Dispatch {
    pub fn new(
        comments: Comments,
        channel: Option<Arc<dyn AgentChannel>>,
        config: Arc<dyn ConfigRepository>,
        modes: ReviewModes,
        publisher: Arc<dyn PendingReview>,
    ) -> Self {
        Self {
            comments,
            channel,
            config,
            modes,
            publisher,
        }
    }

    /// Which harness a request would reach, or none.
    pub fn harness(&self) -> Option<&'static str> {
        self.channel.as_ref().map(|channel| channel.harness())
    }

    /// Sent now if the agent is free, queued behind what it is on otherwise.
    /// Behind anything already queued too, so the order the reviewer pressed
    /// in is the order the agent hears.
    pub fn submit(&self, id: &str, purpose: Purpose, note: Option<String>) -> Result<()> {
        let channel = self.channel()?;
        let found = self.comments.all()?;
        let others = |comment: &&crate::comments::domain::Comment| comment.id != id;
        let busy = found
            .comments
            .iter()
            .chain(&found.drifted)
            .filter(others)
            .any(|comment| comment.in_flight())
            || found.queue().iter().any(others);
        if busy {
            self.comments.queued(id, channel.harness(), purpose, note)?;
            return Ok(());
        }
        self.deliver(id, purpose, note.as_deref())
    }

    /// Sent now, whatever is ahead of it.
    pub fn deliver(&self, id: &str, purpose: Purpose, note: Option<&str>) -> Result<()> {
        let channel = self.channel()?;
        let config = self.config.read()?;
        let mode = self.modes.current()?.mode;
        let text = match purpose {
            Purpose::Answer => {
                let comment = self.comments.get(id)?;
                let turn = channel.resume_answer();
                let text =
                    message::answer(&comment, mode, config.send_instruction(), turn.is_none());
                if let Some(turn) = turn {
                    let harness = channel.harness();
                    self.comments.sent(id, harness, purpose)?;
                    let comments = self.comments.clone();
                    let id = id.to_owned();
                    std::thread::spawn(move || {
                        if let Err(error) = comments.finish_answer(&id, harness, turn.answer(&text))
                        {
                            eprintln!("Could not record the answer for thread {id}: {error}");
                        }
                    });
                    return Ok(());
                }
                text
            }
            Purpose::Pending => {
                // A thread off the diff could never have its comment written,
                // so the agent is not asked to write one.
                let thread = self.comments.live(id)?;
                message::pending(
                    &thread,
                    self.replacing(&thread).as_deref(),
                    mode,
                    config.pending_instruction(),
                    note.unwrap_or_default(),
                )
            }
        };
        channel.send(&text)?;
        // Only once the transport took it: a thread marked as sent that never
        // left would sit on screen waiting for an answer nobody was asked for.
        self.comments.sent(id, channel.harness(), purpose)?;
        Ok(())
    }

    /// The next queued thread, sent once the agent owes nothing: the id that
    /// went, or none.
    pub fn advance(&self) -> Result<Option<String>> {
        if self.channel.is_none() {
            return Ok(None);
        }
        let found = self.comments.all()?;
        if found.in_flight() {
            return Ok(None);
        }
        let Some(next) = found.queue().into_iter().next() else {
            return Ok(None);
        };
        let Some(waiting) = &next.conversation.waiting else {
            return Ok(None);
        };
        self.deliver(&next.id, waiting.purpose, waiting.note.as_deref())?;
        Ok(Some(next.id.clone()))
    }

    fn channel(&self) -> Result<&Arc<dyn AgentChannel>> {
        Ok(self.channel.as_ref().ok_or(AgentError::NoSession)?)
    }

    /// What a regenerated comment replaces, read off the pull request when
    /// farol can. Without it the agent still writes a comment; it just cannot
    /// write "the same, but shorter".
    fn replacing(&self, thread: &crate::comments::domain::Comment) -> Option<String> {
        let pending = thread.pending.as_ref()?;
        let remote = self
            .publisher
            .remote(std::slice::from_ref(&pending.id))
            .ok()?;
        match remote.into_iter().next()?.state {
            RemoteState::Pending { body } => Some(body),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::comments::application::testing::World;
    use crate::comments::domain::{Author, Purpose, Stage};
    use crate::diff::domain::Side;

    fn stage(world: &World, id: &str) -> Option<Stage> {
        world
            .comments
            .get(id)
            .unwrap()
            .conversation
            .waiting
            .map(|w| w.stage)
    }

    #[test]
    fn a_second_request_waits_for_the_first_and_goes_once_it_is_answered() {
        // Sent straight away, the second landed in the middle of the agent's
        // work on the first and took it over.
        let world = World::ready();
        let first = world.thread();
        let second = world
            .comments
            .add_lines("src/a.rs", Side::New, 40, 42, "And this?")
            .unwrap();

        world.send_comment().execute(&first.id).unwrap();
        world.send_comment().execute(&second.id).unwrap();

        assert_eq!(world.channel.sent().len(), 1, "the second is held back");
        assert_eq!(stage(&world, &second.id), Some(Stage::Queued));
        assert_eq!(
            world.advance_queue().execute().unwrap(),
            None,
            "the agent still owes the first"
        );

        world
            .comments
            .reply(&first.id, Author::Agent("Claude Code".into()), "Done.")
            .unwrap();
        assert_eq!(
            world.advance_queue().execute().unwrap(),
            Some(second.id.clone())
        );
        assert_eq!(world.channel.sent().len(), 2);
        assert!(world.channel.sent()[1].contains(&second.id));
        assert_eq!(stage(&world, &second.id), Some(Stage::Sent));
    }

    #[test]
    fn a_queued_thread_can_be_sent_anyway_while_the_first_is_still_owed() {
        let world = World::ready();
        let first = world.thread();
        let second = world
            .comments
            .add_lines("src/a.rs", Side::New, 40, 42, "And this?")
            .unwrap();
        world.send_comment().execute(&first.id).unwrap();
        world.send_comment().execute(&second.id).unwrap();

        world.send_anyway().execute(&second.id).unwrap();

        assert_eq!(world.channel.sent().len(), 2);
        assert_eq!(stage(&world, &second.id), Some(Stage::Sent));
    }

    #[test]
    fn a_queued_pending_comment_keeps_the_reviewers_note_until_it_goes() {
        let world = World::ready();
        let first = world.thread();
        let second = world
            .comments
            .add_lines("src/a.rs", Side::New, 40, 42, "And this?")
            .unwrap();
        world.send_comment().execute(&first.id).unwrap();

        world
            .generate_pending()
            .execute(&second.id, "shorter")
            .unwrap();
        let waiting = world
            .comments
            .get(&second.id)
            .unwrap()
            .conversation
            .waiting
            .unwrap();
        assert_eq!(
            (waiting.stage, waiting.purpose),
            (Stage::Queued, Purpose::Pending)
        );

        world.comments.close(&first.id).unwrap();
        world.advance_queue().execute().unwrap();
        let sent = &world.channel.sent()[1];
        assert!(sent.contains("For this one: shorter"), "{sent}");
    }
}
