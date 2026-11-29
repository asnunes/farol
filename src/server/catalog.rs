use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, oneshot, watch};

use super::{
    AppState, ServerEntry, SessionConfig, routes,
    session::{ReviewScopeInfo, Session},
    watch::WatchHandle,
};
use crate::error::{Error, Result};
use crate::review_sessions::{NameBook, Names};
use crate::shared::paths::write_json;

#[derive(Clone)]
pub(super) struct Catalog {
    pub notices: broadcast::Sender<(String, String)>,
    commands: std::sync::mpsc::Sender<Command>,
    pub sessions: watch::Receiver<BTreeMap<String, Live>>,
}

impl Catalog {
    pub fn start(
        file: PathBuf,
        server: ServerEntry,
        prepare: super::Prepare,
        shutdown: Arc<tokio::sync::Notify>,
    ) -> Result<Self> {
        let names = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => NameBook::default(),
            Err(e) => return Err(e.into()),
        };
        let (publish, sessions) = watch::channel(BTreeMap::new());
        let (notices, _) = broadcast::channel(64);
        let output = notices.clone();
        let (commands, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut owner = Owner {
                notices: output,
                names,
                file,
                server,
                prepare,
                publish,
                handles: BTreeMap::new(),
                serial: 0,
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
        Ok(Self {
            commands,
            sessions,
            notices,
        })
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

    pub fn list(&self) -> Vec<ReviewInfo> {
        self.sessions.borrow().values().map(Live::info).collect()
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct OpenRequest {
    pub root: PathBuf,
    pub name: Option<String>,
    pub mode: Option<crate::comments::domain::ReviewMode>,
    pub config: SessionConfig,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ReviewInfo {
    pub id: String,
    pub repo: String,
    pub key: String,
    pub alias: String,
    pub root: PathBuf,
    pub branch: String,
    pub base: String,
    pub available: bool,
}

impl ReviewInfo {
    pub fn path(&self) -> String {
        format!("/r/{}/{}", self.repo, self.alias)
    }
    pub fn label(&self) -> String {
        format!("{}/{}", self.repo, self.alias)
    }
}

#[derive(Clone)]
pub(super) struct Live {
    id: String,
    names: Names,
    state: Arc<AppState>,
    pub router: axum::Router,
}

impl Live {
    fn info(&self) -> ReviewInfo {
        let entry = self.state.session.identity();
        ReviewInfo {
            id: self.id.clone(),
            repo: self.names.repo.clone(),
            key: self.names.key.clone(),
            alias: self.names.alias.clone(),
            available: entry.root.is_dir(),
            root: entry.root,
            branch: entry.branch,
            base: entry.base,
        }
    }
}

struct Owner {
    notices: broadcast::Sender<(String, String)>,
    names: NameBook,
    file: PathBuf,
    server: ServerEntry,
    prepare: super::Prepare,
    publish: watch::Sender<BTreeMap<String, Live>>,
    handles: BTreeMap<String, (watch::Sender<bool>, WatchHandle)>,
    serial: u64,
}

impl Owner {
    fn open(&mut self, request: OpenRequest) -> Result<ReviewInfo> {
        let root = request.root.canonicalize()?;
        let prepared = (self.prepare)(&root, &request.config)?;
        let existing = self
            .publish
            .borrow()
            .values()
            .find(|s| s.state.session.identity().root == root)
            .cloned();
        let occupied = self
            .publish
            .borrow()
            .values()
            .filter(|s| s.state.session.identity().root != root)
            .map(|s| format!("{}/{}", s.names.repo, s.names.alias))
            .collect();
        let mut book = self.names.clone();
        let names = book.assign(
            &prepared.common_dir,
            &root,
            &prepared.project,
            request.name.as_deref(),
            &occupied,
        )?;
        if let Some(mode) = request.mode {
            prepared.choose_mode.execute(mode)?;
        }
        write_json(&self.file, &book)?;
        self.names = book;
        let scope = ReviewScopeInfo {
            root,
            branch: prepared.branch,
            base: prepared.base,
        };
        let live = if let Some(mut live) = existing {
            live.state.session.configure(request.config, scope);
            live.names = names;
            for kind in ["map", "comments"] {
                let _ = live.state.changes.send(kind.into());
                let _ = self.notices.send((live.id.clone(), kind.into()));
            }
            live
        } else {
            let session = Arc::new(Session::new(prepared.factory, request.config, scope));
            self.serial += 1;
            let id = format!(
                "{}.{}-{:x}-{:x}-{}",
                names.repo, names.key, self.server.pid, self.server.port, self.serial
            );
            let (changes, _) = broadcast::channel(16);
            let local = changes.clone();
            let global = self.notices.clone();
            let source = id.clone();
            let watcher = super::watch::spawn(
                prepared.git_dir,
                prepared.common_dir,
                move |kind| {
                    let _ = local.send(kind.to_string());
                    let _ = global.send((source.clone(), kind.to_string()));
                },
                session.changes(),
                prepared.check_head,
            );
            let (stop, stopping) = watch::channel(false);
            let state = Arc::new(AppState {
                session,
                changes,
                stopping,
            });
            self.handles.insert(id.clone(), (stop, watcher));
            Live {
                id,
                names,
                router: routes::review_router(state.clone()),
                state,
            }
        };
        let info = live.info();
        self.publish.send_modify(|all| {
            all.insert(live.id.clone(), live);
        });
        Ok(info)
    }

    fn close(&mut self, id: &str) -> Result<()> {
        let (stop, watcher) = self.handles.remove(id).ok_or_else(|| {
            Error::msg("review is closed. Run farol reviews to list open reviews.")
        })?;
        stop.send_replace(true);
        drop(watcher);
        self.publish.send_modify(|all| {
            all.remove(id);
        });
        Ok(())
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
