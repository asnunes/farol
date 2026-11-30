//! Handing threads to the agent one at a time.

use std::sync::Arc;

use crate::agent::domain::{AgentChannel, AgentError};
use crate::comments::application::{Comments, ReviewModes, WritePending, message};
use crate::comments::domain::{Author, Purpose};
use crate::config::domain::ConfigRepository;
use crate::error::Result;

/// Dispatches requests about a review thread in order, so a second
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
    write_pending: WritePending,
}

impl Dispatch {
    pub fn new(
        comments: Comments,
        channel: Option<Arc<dyn AgentChannel>>,
        config: Arc<dyn ConfigRepository>,
        modes: ReviewModes,
        write_pending: WritePending,
    ) -> Self {
        Self {
            comments,
            channel,
            config,
            modes,
            write_pending,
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
        let thread = match purpose {
            Purpose::Answer => self.comments.get(id)?,
            Purpose::Pending => self.comments.live(id)?,
        };
        let reply = channel.request(|via| match purpose {
            Purpose::Answer => message::answer(&thread, mode, config.send_instruction(), via),
            Purpose::Pending => message::pending(
                &thread,
                self.write_pending.replacing(&thread).as_deref(),
                mode,
                config.pending_instruction(),
                note.unwrap_or_default(),
                via,
            ),
        })?;
        let harness = channel.harness();
        self.comments.sent(id, harness, purpose)?;
        if let Some(reply) = reply {
            let dispatch = self.clone();
            let id = id.to_owned();
            std::thread::spawn(move || {
                if let Err(error) = dispatch.finish(&id, harness, purpose, reply.receive()) {
                    eprintln!("Could not record the result for thread {id}: {error}");
                }
            });
        }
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

    fn finish(
        &self,
        id: &str,
        harness: &str,
        purpose: Purpose,
        reply: std::io::Result<String>,
    ) -> Result<()> {
        let body = match reply {
            Ok(body) if !body.trim().is_empty() => body,
            Ok(_) => {
                return self
                    .comments
                    .delivery_notice(id, "The agent finished without a written answer.");
            }
            Err(error) => {
                eprintln!("Could not capture the agent response for thread {id}: {error}");
                return self.comments.delivery_notice(id, "Farol could not confirm a completed answer. Check the agent session before sending again.");
            }
        };
        let author = Author::Agent(harness.into());
        match purpose {
            Purpose::Answer => self.comments.reply(id, author, &body).map(|_| ()),
            Purpose::Pending => match self.write_pending.execute(id, &body, author) {
                Ok(_) => Ok(()),
                Err(error) => self
                    .comments
                    .delivery_notice(id, &format!("Could not save the pending comment: {error}")),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::comments::application::testing::World;
    use crate::comments::domain::{Author, Purpose, Stage};
    use crate::diff::domain::Side;

    #[test]
    fn a_captured_pending_comment_is_written_to_the_pending_review() {
        let world = World::ready();
        let thread = world.thread();
        world
            .comments
            .sent(&thread.id, "Codex", Purpose::Pending)
            .unwrap();
        world
            .dispatch()
            .finish(
                &thread.id,
                "Codex",
                Purpose::Pending,
                Ok("Explain this line.".into()),
            )
            .unwrap();
        let updated = world.comments.get(&thread.id).unwrap();
        let pending = updated.pending.unwrap();
        assert_eq!(pending.by, Author::Agent("Codex".into()));
        assert_eq!(
            world.publisher.state_of(&pending.id),
            crate::comments::domain::RemoteState::Pending {
                body: "Explain this line.".into()
            }
        );
        assert!(updated.conversation.waiting.is_none());
    }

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
