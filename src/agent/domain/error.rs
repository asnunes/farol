//! What reaching a session refuses, in its own vocabulary.

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("This request is already queued or running.")]
    Busy,
    #[error(
        "no agent session is connected to this review\nChoose an independent provider in Settings → Agents, ask the agent to run `farol connect`, or copy the comment instead."
    )]
    NoSession,

    #[error(
        "the {harness} session linked to this review is no longer listening\nAsk the agent in the session that should receive comments to run `farol connect`; the open review will follow it."
    )]
    Gone { harness: &'static str },

    #[error("cannot run codex\nInstall Codex CLI, or copy the comment instead.")]
    Unavailable,

    #[error("{harness} would not take the message: {why}")]
    Refused { harness: &'static str, why: String },
}
