use crate::error::Result;
use crate::shared::paths::Workspace;

pub(super) fn run() -> Result<()> {
    let root = Workspace::here()?.root().canonicalize()?;
    let review = super::wiring::connect_agent()?.execute(&root, super::wiring::agent_here())?;
    println!("Connected to {}.", review.label());
    Ok(())
}
