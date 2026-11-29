//! The HTTP transport, and nothing else.
//!
//! Split by what each part is: `routes` turns requests into use-case calls,
//! `watch` pushes changes at the browser, `view` shapes what the screen reads,
//! `assets` serves the frontend. What is left here is starting and stopping.

mod assets;
mod cases;
mod control;
pub mod detach;
mod health;
mod local_request;
mod registry;
mod routes;
mod server_list;
mod session;
pub mod view;
mod watch;

pub use cases::{
    ConfigUseCases, GitHubCases, ReadingCases, ServerUseCaseFactory, ServerUseCases, ThreadCases,
};
pub use registry::{Launch, Registry, ServerEntry};
pub use server_list::ServerList;
pub use session::SessionConfig;

use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::broadcast;
// `watch` next door is the file watcher; this one is the shutdown signal.
use tokio::sync::watch as signal;

use crate::error::{Error, Result};

/// Which port to listen on, and what to do if it is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Port {
    /// Whatever is free from `FIRST_PORT` upward. What you get when you did not
    /// ask for anything in particular.
    Free,
    /// This one and no other. Asking for a port and silently getting a
    /// different one would send you to the wrong tab.
    Exactly(u16),
    /// Whatever the OS hands out. For tests, which then read it back.
    Ephemeral,
}

/// Where the search starts. Above the usual dev-server crowd (3000, 5173, 8080)
/// so the first review of the day normally lands here.
pub const FIRST_PORT: u16 = 4600;

/// How far to look before giving up. Far enough for more reviews than anyone
/// opens at once, short enough that a machine with something odd going on says
/// so instead of scanning forever.
const PORTS_TO_TRY: u16 = 64;

pub struct ServeConfig {
    pub preferences: ConfigUseCases,
    pub check_head: crate::diff::application::CheckHead,
    pub factory: Arc<dyn ServerUseCaseFactory>,
    pub session: SessionConfig,
    pub port: Port,
    pub open_browser: bool,
    pub git_dir: PathBuf,
    pub common_dir: PathBuf,
    /// The working tree, for the list of what is running.
    pub repo: PathBuf,
    /// Where this server writes itself down, so `farol servers` can find it.
    pub registry: Arc<Registry>,
    /// Initial identity; subsequent requests follow the working tree.
    pub branch: String,
    pub base: String,
}

struct AppState {
    preferences: ConfigUseCases,
    /// Transport holds use cases and nothing else: the routes translate HTTP
    /// into a call and back, and own no business logic of their own.
    session: Arc<session::Session>,
    changes: broadcast::Sender<String>,
    /// Turns true when the process has been asked to stop.
    ///
    /// The change stream has to know. Graceful shutdown waits for every
    /// connection in flight to finish, and a stream that never ends is a
    /// connection that never ends — so a browser sitting on this route was
    /// enough to make the server ignore a `SIGTERM` for good.
    stopping: signal::Receiver<bool>,
    /// Asked for by the page: the reviewer finished and stops the server from
    /// the screen, the same graceful way a `SIGTERM` does.
    stop: Arc<tokio::sync::Notify>,
}

impl AppState {
    fn new(
        session: session::Session,
        preferences: ConfigUseCases,
        stopping: signal::Receiver<bool>,
    ) -> (Arc<Self>, broadcast::Sender<String>) {
        let (changes, _) = broadcast::channel(16);
        let state = Arc::new(Self {
            session: Arc::new(session),
            preferences,
            changes: changes.clone(),
            stopping,
            stop: Arc::new(tokio::sync::Notify::new()),
        });
        (state, changes)
    }
}

/// The routes, separated from the listener so they can be driven directly in a
/// test — which is the whole reason the collaborators are injected.
pub struct Server {
    config: ServeConfig,
}

impl Server {
    pub fn new(config: ServeConfig) -> Self {
        Self { config }
    }

    pub fn run(self) -> Result<()> {
        let runtime = tokio::runtime::Runtime::new().map_err(|e| Error::msg(e.to_string()))?;
        runtime.block_on(async move { serve(self.config).await })
    }
}

async fn serve(config: ServeConfig) -> Result<()> {
    let registry = config.registry.clone();
    let (stopping, stops) = signal::channel(false);

    let listener = bind(config.port).await?;
    let addr = listener
        .local_addr()
        .map_err(|e| Error::msg(e.to_string()))?;
    let url = format!("http://{addr}");

    // Announced before anything else: whoever started this is waiting for a
    // port, and if it is a detached parent it is watching the registry for it.
    let entry = ServerEntry {
        port: addr.port(),
        pid: std::process::id(),
        repo: config.repo,
        branch: config.branch,
        base: config.base,
    };
    registry.register(&entry)?;

    let session = session::Session::new(
        config.factory,
        config.session,
        entry.clone(),
        registry.clone(),
    );
    let (state, changes) = AppState::new(session, config.preferences, stops);
    follow_queue(state.session.clone(), changes.subscribe());
    watch::spawn(
        config.git_dir,
        config.common_dir,
        changes,
        state.session.changes(),
        config.check_head,
    );

    // The same entry the registry holds, so that asking the server who it is
    // and asking the file who it should be can be compared.
    let asked = state.stop.clone();
    let app = routes::router(state);

    println!("farol is reading at {url}");
    #[cfg(target_os = "macos")]
    if config.open_browser {
        let _ = std::process::Command::new("open").arg(&url).spawn();
    }

    let served = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = stopped() => {}
                _ = asked.notified() => {}
            }
            // Say so before the wait begins, or the wait never ends: the open
            // change streams have to close themselves, and nothing else is
            // going to close them.
            let _ = stopping.send(true);
        })
        .await
        .map_err(|e| Error::msg(e.to_string()));

    // Taking itself out of the list is the whole reason shutdown is graceful.
    // A server that is cut down leaves its entry behind, and the next read of
    // the registry clears it.
    registry.deregister(entry.port)?;
    served
}

/// Move the agent's queue on whenever a thread changes, and once at the start
/// for a queue left from before.
///
/// A thread changes when the agent answers, closes it or writes its pending
/// comment, from its own process: the file landing is the only word the
/// server gets that the agent is free. Moving the queue writes a thread too,
/// which comes back here and finds the agent busy again.
fn follow_queue(session: Arc<session::Session>, mut changes: broadcast::Receiver<String>) {
    use broadcast::error::RecvError;

    tokio::spawn(async move {
        loop {
            let open = session.clone();
            let moved = routes::away(move || open.open()?.threads.advance_queue.execute());
            if let Err(error) = moved.await {
                eprintln!("warning: cannot move the agent's queue: {error}");
            }
            // Then wait for the next change to a thread. Falling behind means
            // events were dropped, one of them maybe a thread's, so it moves
            // the queue too rather than wait for a change that already came.
            loop {
                match changes.recv().await {
                    Ok(kind) if kind == "comments" => break,
                    Ok(_) => {}
                    Err(RecvError::Lagged(_)) => break,
                    Err(RecvError::Closed) => return,
                }
            }
        }
    });
}

/// Take the port that was asked for, or find one.
async fn bind(port: Port) -> Result<tokio::net::TcpListener> {
    let one = async |p: u16| tokio::net::TcpListener::bind(("127.0.0.1", p)).await;

    match port {
        Port::Exactly(p) => one(p)
            .await
            .map_err(|e| Error::msg(format!("cannot listen on port {p}: {e}"))),
        Port::Ephemeral => one(0)
            .await
            .map_err(|e| Error::msg(format!("cannot listen: {e}"))),
        Port::Free => {
            for p in FIRST_PORT..FIRST_PORT.saturating_add(PORTS_TO_TRY) {
                if let Ok(listener) = one(p).await {
                    return Ok(listener);
                }
            }
            Err(Error::msg(format!(
                "no free port between {FIRST_PORT} and {} — pass --port to choose one",
                FIRST_PORT + PORTS_TO_TRY - 1
            )))
        }
    }
}

/// Ctrl-C, or a `kill` from whatever started us.
///
/// Returning from `serve` rather than being cut down mid-flight is what lets
/// the process run its exit handlers — which is also how the integration tests
/// get anything back from it.
async fn stopped() {
    let interrupt = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    {
        let mut term =
            match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                Ok(s) => s,
                Err(_) => return interrupt.await,
            };
        tokio::select! {
            _ = interrupt => {}
            _ = term.recv() => {}
        }
    }

    #[cfg(not(unix))]
    interrupt.await;
}

#[cfg(test)]
mod tests {
    //! Starting and stopping is exercised in `tests/server.rs`, against the
    //! real binary. What is left here is the wiring between the state and the
    //! channel, which no request can observe directly.

    use super::*;

    #[test]
    fn the_state_hands_out_the_channel_the_watcher_writes_to() {
        // The watcher and the SSE route have to meet on the same channel, or
        // the browser is told nothing and never reloads.
        let (_dir, use_cases) = crate::testing::server_use_cases();
        let (state, changes) = AppState::new(
            routes::tests::session(use_cases, _dir.path()),
            ConfigUseCases::new(
                Arc::new(crate::testing::InMemoryConfigRepository::default()),
                Arc::new(crate::testing::InMemoryLensCatalog::default()),
            ),
            signal::channel(false).1,
        );

        let mut rx = state.changes.subscribe();
        changes.send("map".into()).unwrap();

        assert_eq!(rx.try_recv().unwrap(), "map");
    }

    #[tokio::test]
    async fn a_port_nobody_asked_for_is_the_first_free_one() {
        let listener = bind(Port::Free).await.unwrap();

        let port = listener.local_addr().unwrap().port();
        assert!(
            (FIRST_PORT..FIRST_PORT + PORTS_TO_TRY).contains(&port),
            "{port} is outside the range farol searches"
        );
    }

    #[tokio::test]
    async fn the_search_steps_over_ports_that_are_taken() {
        // Two reviews open at once is the ordinary case — one per worktree.
        let first = bind(Port::Free).await.unwrap();
        let second = bind(Port::Free).await.unwrap();

        assert_ne!(
            first.local_addr().unwrap().port(),
            second.local_addr().unwrap().port()
        );
    }

    #[tokio::test]
    async fn a_port_that_was_asked_for_is_the_one_you_get_or_none() {
        // Quietly serving somewhere else would send the reviewer to a tab with
        // nothing in it, or worse, to somebody else's review.
        let held = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let taken = held.local_addr().unwrap().port();

        let err = bind(Port::Exactly(taken)).await.unwrap_err();

        let msg = err.to_string();
        assert!(msg.contains(&taken.to_string()), "{msg}");
        assert!(msg.contains("cannot listen"), "{msg}");
    }

    #[tokio::test]
    async fn asking_for_zero_lets_the_operating_system_choose() {
        let listener = bind(Port::Ephemeral).await.unwrap();

        assert_ne!(listener.local_addr().unwrap().port(), 0);
    }
}
