use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::sync::{broadcast, watch};

use super::live_review::{LiveReview, ReviewHandle};
use super::{Command, OpenRequest};
use crate::error::{Error, Result};
use crate::review_sessions::application::{RegisterReviewNames, ReviewNameRequest};
use crate::review_sessions::presentation::ReviewInfo;
use crate::server::{Prepare, ServerEntry, session::ReviewScopeInfo};

pub(super) struct Owner {
    notices: broadcast::Sender<(String, String)>,
    names: RegisterReviewNames,
    server: ServerEntry,
    prepare: Prepare,
    publish: watch::Sender<BTreeMap<String, LiveReview>>,
    handles: BTreeMap<String, ReviewHandle>,
    serial: u64,
    runtime: tokio::runtime::Handle,
}

impl Owner {
    pub(super) fn start(
        names: RegisterReviewNames,
        server: ServerEntry,
        prepare: Prepare,
        publish: watch::Sender<BTreeMap<String, LiveReview>>,
        notices: broadcast::Sender<(String, String)>,
        shutdown: Arc<tokio::sync::Notify>,
    ) -> std::sync::mpsc::Sender<Command> {
        let (commands, receive) = std::sync::mpsc::channel();
        let runtime = tokio::runtime::Handle::current();
        std::thread::spawn(move || {
            let mut owner = Owner {
                notices,
                names,
                server,
                prepare,
                publish,
                handles: BTreeMap::new(),
                serial: 0,
                runtime,
            };
            for command in receive {
                match command {
                    Command::Shutdown => break,
                    Command::Open(request, reply) => {
                        let _ = reply.send(owner.open(request));
                    }
                    Command::Close(id, reply) => {
                        let outcome = owner.close(&id);
                        let last = outcome.is_ok() && owner.handles.is_empty();
                        let _ = reply.send(outcome);
                        if last {
                            shutdown.notify_one();
                            break;
                        }
                    }
                }
            }
        });
        commands
    }

    fn open(&mut self, request: OpenRequest) -> Result<ReviewInfo> {
        let root = request.root.canonicalize()?;
        let prepared = (self.prepare)(&root, &request.config)?;
        let existing = self
            .publish
            .borrow()
            .values()
            .find(|s| s.root() == root)
            .cloned();
        let open_reviews: Vec<_> = self
            .publish
            .borrow()
            .values()
            .map(|s| (s.root(), s.names.clone()))
            .collect();
        let names = self.names.execute(
            ReviewNameRequest {
                common: &prepared.common_dir,
                root: &root,
                origin_project: prepared.origin_project.as_deref(),
                alias: request.name.as_deref(),
            },
            open_reviews,
            || {
                if let Some(mode) = request.mode {
                    prepared.choose_mode.execute(mode)?;
                }
                Ok(())
            },
        )?;
        let scope = ReviewScopeInfo {
            root,
            branch: prepared.branch.clone(),
            base: prepared.base.clone(),
        };
        let live = if let Some(live) = existing {
            live.reconfigure(request.config, scope, names, &self.notices)
        } else {
            self.serial += 1;
            let id = format!(
                "{}.{}-{:x}-{:x}-{}",
                names.repo, names.key, self.server.pid, self.server.port, self.serial
            );
            let (live, handle) = LiveReview::start(
                id.clone(),
                names,
                request.config,
                scope,
                prepared,
                self.notices.clone(),
                &self.runtime,
            );
            self.handles.insert(id, handle);
            live
        };
        let info = live.info();
        self.publish.send_modify(|all| {
            all.insert(live.id.clone(), live);
        });
        Ok(info)
    }

    fn close(&mut self, id: &str) -> Result<()> {
        let handle = self.handles.remove(id).ok_or_else(|| {
            Error::msg("review is closed. Run farol reviews to list open reviews.")
        })?;
        handle.close();
        self.publish.send_modify(|all| {
            all.remove(id);
        });
        Ok(())
    }
}
