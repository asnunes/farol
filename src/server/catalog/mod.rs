use super::OpenRequest;
use std::collections::BTreeMap;
use std::sync::Arc;

use tokio::sync::{broadcast, oneshot, watch};

use super::{Prepare, ServerEntry};
use crate::error::{Error, Result};
use crate::review_sessions::application::RegisterReviewNames;
use crate::review_sessions::presentation::ReviewInfo;
use live_review::LiveReview;
use owner::Owner;

mod follow_queue;
mod live_review;
mod owner;

#[derive(Clone)]
pub(super) struct Catalog {
    notices: broadcast::Sender<Notice>,
    commands: std::sync::mpsc::Sender<Command>,
    sessions: watch::Receiver<BTreeMap<String, LiveReview>>,
}

impl Catalog {
    pub fn start(
        names: RegisterReviewNames,
        server: ServerEntry,
        prepare: Prepare,
        shutdown: Arc<tokio::sync::Notify>,
    ) -> Self {
        let (publish, sessions) = watch::channel(BTreeMap::new());
        let (notices, _) = broadcast::channel(64);
        let commands = Owner::start(names, server, prepare, publish, notices.clone(), shutdown);
        Self {
            commands,
            sessions,
            notices,
        }
    }

    pub async fn open(&self, request: OpenRequest) -> Result<ReviewInfo> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(Command::Open(request, reply))
            .map_err(|_| stopped())?;
        answer.await.map_err(|_| stopped())?
    }

    pub async fn close(&self, id: String) -> Result<()> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(Command::Close(id, reply))
            .map_err(|_| stopped())?;
        answer.await.map_err(|_| stopped())?
    }

    pub fn shutdown(&self) {
        let _ = self.commands.send(Command::Shutdown);
    }

    pub fn router_for(&self, id: &str) -> Option<axum::Router> {
        self.sessions
            .borrow()
            .get(id)
            .map(|live| live.router.clone())
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Notice> {
        self.notices.subscribe()
    }

    pub async fn changed(&mut self) -> Result<()> {
        self.sessions.changed().await.map_err(|_| stopped())
    }

    pub fn list(&self) -> Vec<ReviewInfo> {
        self.sessions
            .borrow()
            .values()
            .map(LiveReview::info)
            .collect()
    }
}

fn stopped() -> Error {
    Error::msg("server is stopping. Run farol open again.")
}

enum Command {
    Shutdown,
    Open(OpenRequest, oneshot::Sender<Result<ReviewInfo>>),
    Close(String, oneshot::Sender<Result<()>>),
}

pub(super) type Notice = (String, String, Option<super::revision::Revision>);

impl crate::review_sessions::domain::SessionLinks for Catalog {
    fn replace_agent(&self, id: &str, agent: crate::agent::domain::AgentAddress) -> bool {
        let sessions = self.sessions.borrow();
        let Some(review) = sessions.get(id) else {
            return false;
        };
        review.connect(agent, &self.notices);
        true
    }
}
