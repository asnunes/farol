use super::Notice;
use crate::review_sessions::{domain::Names, presentation::ReviewInfo};
use crate::server::{
    AppState, Prepared, SessionConfig, routes,
    session::{ReviewScopeInfo, Session},
    watch,
};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{broadcast, watch as signal};

#[derive(Clone)]
pub(super) struct LiveReview {
    pub(super) id: String,
    pub(super) names: Names,
    state: Arc<AppState>,
    pub(super) router: axum::Router,
}

impl LiveReview {
    pub(super) fn start(
        id: String,
        names: Names,
        config: SessionConfig,
        scope: ReviewScopeInfo,
        prepared: Prepared,
        notices: broadcast::Sender<Notice>,
        runtime: &tokio::runtime::Handle,
    ) -> (Self, ReviewHandle) {
        let session = Arc::new(Session::new(prepared.factory, config, scope));
        let (changes, _) = broadcast::channel(16);
        let (stop, stopping) = signal::channel(false);
        runtime.spawn(super::follow_queue::follow_queue(
            session.clone(),
            changes.subscribe(),
            stopping.clone(),
        ));
        let local = changes.clone();
        let source = id.clone();
        let watcher = watch::spawn(
            prepared.git_dir,
            prepared.common_dir,
            move |kind, revision| {
                let _ = local.send(kind.to_string());
                let _ = notices.send((source.clone(), kind.to_string(), revision));
            },
            session.changes(),
            prepared.check_head,
        );
        let state = Arc::new(AppState {
            session,
            changes,
            stopping,
        });
        (
            Self {
                id,
                names,
                router: routes::review_router(state.clone()),
                state,
            },
            ReviewHandle { stop, watcher },
        )
    }

    pub(super) fn reconfigure(
        mut self,
        config: SessionConfig,
        scope: ReviewScopeInfo,
        names: Names,
        notices: &broadcast::Sender<Notice>,
    ) -> Self {
        self.state.session.configure(config, scope);
        self.names = names;
        for kind in ["map", "comments", "pull-request"] {
            let _ = self.state.changes.send(kind.into());
            let _ = notices.send((self.id.clone(), kind.into(), None));
        }
        self
    }

    pub(super) fn connect(
        &self,
        agent: crate::agent::domain::AgentAddress,
        notices: &broadcast::Sender<Notice>,
    ) {
        self.state.session.connect(agent);
        let _ = self.state.changes.send("comments".into());
        let _ = notices.send((self.id.clone(), "comments".into(), None));
    }

    pub(super) fn root(&self) -> PathBuf {
        self.state.session.identity().root
    }

    pub(super) fn info(&self) -> ReviewInfo {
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

/// Kept by the catalog owner so an in-flight request cannot keep the watcher alive.
pub(super) struct ReviewHandle {
    stop: signal::Sender<bool>,
    watcher: watch::WatchHandle,
}

impl ReviewHandle {
    pub(super) fn close(self) {
        self.stop.send_replace(true);
        drop(self.watcher);
    }
}
