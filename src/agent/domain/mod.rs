mod address;
mod error;
mod provider;
mod provider_id;
pub use provider::*;
pub use provider_id::ProviderId;

pub use address::AgentAddress;
pub use error::*;

/// The session on the other end, whichever harness it runs in.
///
/// One implementation per harness, chosen in the composition root from what the
/// harness exported into the environment. Whoever sends does not learn which.
pub trait AgentChannel: Send + Sync {
    /// How the screen names it: "Send to Claude Code".
    fn harness(&self) -> &'static str;

    /// A delivery route can exist even when the session is idle.
    fn has_route(&self) -> bool {
        true
    }

    /// Resume without submitting a prompt. Only this pre-delivery step may fall back.
    fn resume_answer(&self) -> Option<Box<dyn AnswerTurn>> {
        None
    }

    /// Hand the text to the harness as if the user had typed it.
    ///
    /// `Ok` means the transport took it, and no more: Codex confirms that the
    /// message is queued, Claude Code's socket confirms nothing, and the common
    /// contract keeps the weaker of the two. Nothing here says the agent read it.
    fn send(&self, text: &str) -> Result<(), AgentError>;
}

impl dyn AgentChannel {
    /// All agent requests choose their return path before submitting any prompt.
    pub fn request(
        &self,
        prompt: impl FnOnce(ReplyVia) -> String,
    ) -> Result<Option<CapturedReply>, AgentError> {
        if let Some(turn) = self.resume_answer() {
            return Ok(Some(CapturedReply::direct({
                let text = prompt(ReplyVia::Chat);
                move || turn.answer(&text)
            })));
        }
        self.send(&prompt(ReplyVia::Cli))?;
        Ok(None)
    }
}

/// A connection to the original session, consumed by one review question.
pub trait AnswerTurn: Send {
    fn answer(self: Box<Self>, text: &str) -> std::io::Result<String>;
}

#[derive(Clone, Copy)]
pub enum ReplyVia {
    Chat,
    Cli,
}

pub struct CapturedReply(Box<dyn FnOnce() -> std::io::Result<String> + Send>);
impl CapturedReply {
    pub fn direct(run: impl FnOnce() -> std::io::Result<String> + Send + 'static) -> Self {
        Self(Box::new(run))
    }
    pub fn receive(self) -> std::io::Result<String> {
        (self.0)()
    }
}
