//! Agent requests reserve their review subject and, for an origin, the shared session.

use std::sync::Arc;

use super::{AgentWork, Destination, GeneratePending, Lease, SendComment, Ticket};
use crate::agent::domain::AgentError;
use crate::comments::application::{Comments, ReviewModes, WritePending, message};
use crate::comments::domain::{Author, Purpose};
use crate::config::domain::ConfigRepository;
use crate::config::domain::agents::AgentAction;
use crate::error::Result;

/// Admission is shared across HTTP requests. A queued thread keeps its purpose,
/// concrete recipient and selection beside the review so reopening can resume it.
#[derive(Clone)]
pub struct Dispatch {
    comments: Comments,
    agents: AgentWork,
    config: Arc<dyn ConfigRepository>,
    modes: ReviewModes,
    write_pending: WritePending,
}

impl Dispatch {
    pub fn new(
        comments: Comments,
        agents: AgentWork,
        config: Arc<dyn ConfigRepository>,
        modes: ReviewModes,
        write_pending: WritePending,
    ) -> Self {
        Self {
            comments,
            agents,
            config,
            modes,
            write_pending,
        }
    }

    pub fn recipients(&self) -> Vec<crate::agent::domain::RecipientOption> {
        self.agents.recipients()
    }
    pub fn choices(&self) -> std::collections::BTreeMap<String, Option<String>> {
        self.agents.choices()
    }
    pub fn available(&self, action: &AgentAction) -> Option<String> {
        self.agents.resolve(action).ok().map(|d| d.name().into())
    }

    pub fn submit(
        &self,
        id: &str,
        purpose: Purpose,
        note: Option<String>,
        recipient: Option<crate::agent::domain::Recipient>,
    ) -> Result<()> {
        let action = match purpose {
            Purpose::Answer => &SendComment::ACTION,
            Purpose::Pending => &GeneratePending::ACTION,
        };
        let thread = self.comments.get(id)?;
        if thread.conversation.waiting.is_some() {
            return Err(AgentError::Busy.into());
        }
        let (dest, ticket) = self.admit(action, Some(id), recipient)?;
        self.schedule(id, purpose, note, dest, ticket)
    }

    pub(super) fn admit(
        &self,
        action: &AgentAction,
        thread: Option<&str>,
        recipient: Option<crate::agent::domain::Recipient>,
    ) -> Result<(Destination, Ticket)> {
        let dest = self.agents.resolve_for_send(action, recipient)?;
        self.advance()?;
        let ticket = self.agents.reserve(thread, &dest)?;
        Ok((dest, ticket))
    }

    fn schedule(
        &self,
        id: &str,
        purpose: Purpose,
        note: Option<String>,
        dest: Destination,
        ticket: Ticket,
    ) -> Result<()> {
        if !ticket.queued {
            return self.deliver(id, purpose, note.as_deref(), dest, ticket.start()?);
        }
        self.comments
            .record_delivery(id, &dest, purpose, true, note.clone())?;
        let dispatch = self.clone();
        let id = id.to_string();
        std::thread::spawn(move || {
            let result = ticket.start().and_then(|lease| {
                let current = dispatch.comments.get(&id)?;
                if current
                    .conversation
                    .waiting
                    .is_some_and(|w| w.stage == crate::comments::domain::Stage::Queued)
                {
                    dispatch.deliver(&id, purpose, note.as_deref(), dest, lease)?;
                }
                Ok(())
            });
            if let Err(err) = result {
                let _ = dispatch.comments.delivery_notice(&id, &err.to_string());
            }
        });
        Ok(())
    }

    fn deliver(
        &self,
        id: &str,
        purpose: Purpose,
        note: Option<&str>,
        dest: Destination,
        lease: Lease,
    ) -> Result<()> {
        let config = self.config.read()?;
        let mode = self.modes.current()?.mode;
        let thread = match purpose {
            Purpose::Answer => self.comments.get(id)?,
            Purpose::Pending => self.comments.live(id)?,
        };
        let context = if matches!(dest, Destination::Independent { .. }) {
            Some(self.comments.prompt_context(&thread)?)
        } else {
            None
        };
        let name = dest.name().to_string();
        self.comments
            .record_delivery(id, &dest, purpose, false, None)?;
        let reply = dest.request(|via| {
            let message = match purpose {
                Purpose::Answer => message::answer(&thread, mode, config.send_instruction(), via),
                Purpose::Pending => message::pending(
                    &thread,
                    self.write_pending.replacing(&thread).as_deref(),
                    mode,
                    config.pending_instruction(),
                    note.unwrap_or_default(),
                    via,
                ),
            };
            match &context {
                Some(context) => format!("{context}\n\n{message}"),
                None => message,
            }
        });
        let id = id.to_string();
        match reply {
            Ok(Some(reply)) => {
                // Direct turns run here and never call `farol thread ack`.
                self.comments.acknowledge(&id, &name)?;
                let dispatch = self.clone();
                std::thread::spawn(move || {
                    let _lease = lease;
                    if let Err(error) = dispatch.finish(&id, &name, purpose, reply.receive()) {
                        eprintln!("Could not record the result for thread {id}: {error}");
                    }
                });
            }
            Ok(None) => {
                let comments = self.comments.clone();
                lease.until(move || !comments.still_waiting(&id));
            }
            Err(e) => {
                self.comments.delivery_notice(&id, &e.to_string())?;
                return Err(e);
            }
        }
        Ok(())
    }

    /// Recover durable requests when reopening a review. Live requests already
    /// have a reservation, including those waiting for their original session.
    pub fn advance(&self) -> Result<Option<String>> {
        let found = self.comments.all()?;
        for comment in found
            .comments
            .iter()
            .chain(&found.drifted)
            .filter(|c| c.in_flight())
        {
            let w = comment
                .conversation
                .waiting
                .as_ref()
                .expect("in-flight thread");
            self.agents
                .observe_existing(&comment.id, w, self.comments.clone());
        }
        let mut first = None;
        for comment in found.queue() {
            let w = comment
                .conversation
                .waiting
                .as_ref()
                .expect("queued thread");
            let Ok(dest) = self.agents.from_target(w.target.clone()) else {
                continue;
            };
            if w.origin_key
                .as_deref()
                .is_some_and(|k| Some(k) != dest.origin_key())
            {
                continue;
            }
            match self.agents.reserve(Some(&comment.id), &dest) {
                Err(crate::error::Error::Agent(AgentError::Busy)) => continue,
                Err(e) => return Err(e),
                Ok(ticket) => {
                    // The previous worker may have finished between listing the
                    // queue and acquiring this slot. Never replay that question.
                    if self
                        .comments
                        .get(&comment.id)?
                        .conversation
                        .waiting
                        .as_ref()
                        != Some(w)
                    {
                        continue;
                    }
                    let ready = !ticket.queued;
                    self.schedule(&comment.id, w.purpose, w.note.clone(), dest, ticket)?;
                    if ready && first.is_none() {
                        first = Some(comment.id.clone());
                    }
                }
            }
        }
        Ok(first)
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

    fn wait_for_delivery(world: &World) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while world.channel.sent().len() < 2 {
            assert!(
                std::time::Instant::now() < until,
                "queued request was never delivered"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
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

        world.send_comment().execute(&first.id, None).unwrap();
        world.send_comment().execute(&second.id, None).unwrap();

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
        wait_for_delivery(&world);
        assert_eq!(world.channel.sent().len(), 2);
        assert!(world.channel.sent()[1].contains(&second.id));
        assert_eq!(stage(&world, &second.id), Some(Stage::Sent));
    }

    #[test]
    fn a_second_submission_cannot_bypass_a_queued_thread() {
        let world = World::ready();
        let first = world.thread();
        let second = world
            .comments
            .add_lines("src/a.rs", Side::New, 40, 42, "And this?")
            .unwrap();
        world.send_comment().execute(&first.id, None).unwrap();
        world.send_comment().execute(&second.id, None).unwrap();

        assert!(world.send_comment().execute(&second.id, None).is_err());
        assert_eq!(world.channel.sent().len(), 1);
        assert_eq!(stage(&world, &second.id), Some(Stage::Queued));
        world.comments.close(&first.id).unwrap();
        wait_for_delivery(&world);
    }

    #[test]
    fn a_queued_pending_comment_keeps_the_reviewers_note_until_it_goes() {
        let world = World::ready();
        let first = world.thread();
        let second = world
            .comments
            .add_lines("src/a.rs", Side::New, 40, 42, "And this?")
            .unwrap();
        world.send_comment().execute(&first.id, None).unwrap();

        world
            .generate_pending()
            .execute(&second.id, "shorter", None)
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
        wait_for_delivery(&world);
        let sent = &world.channel.sent()[1];
        assert!(sent.contains("For this one: shorter"), "{sent}");
    }
}
