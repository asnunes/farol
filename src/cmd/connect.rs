use crate::error::{Error, Result};
use crate::shared::paths::Workspace;

pub(super) fn run() -> Result<()> {
    let agent = super::wiring::agent_here().ok_or_else(|| {
        Error::msg("Run farol connect inside the Codex or Claude Code session that should answer this review.")
    })?;
    let root = Workspace::here()?.root().canonicalize()?;
    for server in super::wiring::registry()?.answering()? {
        if let Some(review) = server.reviews()?.into_iter().find(|r| r.root == root) {
            server.connect_agent(&review.id, &agent)?;
            println!("Connected to {}/{}.", review.repo, review.alias);
            return Ok(());
        }
    }
    Err(Error::msg(
        "No open review for this worktree. Run farol open first.",
    ))
}
