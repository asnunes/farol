use std::sync::Arc;

use tokio::sync::{broadcast, watch};

use crate::server::{routes, session::Session};

/// A queue belongs to one worktree. Check for a pending thread on open and
/// again when that worktree's agent changes a thread from its own process.
pub(super) async fn follow_queue(
    session: Arc<Session>,
    mut changes: broadcast::Receiver<String>,
    mut stopping: watch::Receiver<bool>,
) {
    loop {
        if *stopping.borrow() {
            return;
        }
        let session = session.clone();
        if let Err(error) =
            routes::away(move || session.open()?.threads.advance_queue.execute()).await
        {
            eprintln!("warning: cannot move the agent's queue: {error}");
        }
        loop {
            tokio::select! {
                _ = stopping.changed() => return,
                event = changes.recv() => match event {
                    Ok(kind) if matches!(kind.as_str(), "comments" | "pull-request") => break,
                    Ok(_) => {}
                    // A dropped notification may have been the agent's reply.
                    Err(broadcast::error::RecvError::Lagged(_)) => break,
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
        }
    }
}
