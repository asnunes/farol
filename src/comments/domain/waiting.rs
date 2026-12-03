//! What an agent owes on a thread, and how far along it is.

/// Something owed, and how far along it is as far as farol was told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// The harness it was sent to.
    pub on: String,
    pub since: String,
    pub stage: Stage,
    pub target: crate::agent::domain::AgentTarget,
    pub origin_key: Option<String>,
    pub purpose: Purpose,
    /// The reviewer's words for this one request, held while it is queued.
    pub note: Option<String>,
}

/// What the agent was asked for, which decides what settles the wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// An answer in the thread: `farol thread reply`.
    Answer,
    /// A comment for the pull request: `farol pending write`.
    Pending,
}

/// Queued is held back while the agent is busy with another thread; sent is
/// what farol knows on its own; working is what the agent says when it
/// acknowledges. Nothing in between can be known: neither harness reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stage {
    Queued,
    Sent,
    Working,
}
