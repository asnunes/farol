//! The HTTP transport, and nothing else.
//!
//! Split by what each part is: `routes` turns requests into use-case calls,
//! `watch` pushes changes at the browser, `view` shapes what the screen reads,
//! `assets` serves the frontend. What is left here is starting and stopping.

mod assets;
mod cases;
mod catalog;
pub use crate::review_sessions::domain::{OpenRequest, SessionConfig};
use crate::review_sessions::presentation::ReviewInfo;
mod control;
pub mod detach;
mod health;
mod local_request;
mod registry;
mod routes;

mod revision;
mod session;
pub mod view;
mod watch;

pub use cases::{
    ConfigUseCases, GitHubCases, ReadingCases, ServerUseCaseFactory, ServerUseCases, ThreadCases,
};
pub use registry::{Registry, ServerEntry};

use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::broadcast;
// `watch` next door is the file watcher; this one is the shutdown signal.
use tokio::sync::watch as signal;

use crate::error::{Error, Result};

pub const FIRST_PORT: u16 = 4600;

pub type Prepare = fn(&std::path::Path, &SessionConfig) -> Result<Prepared>;

pub struct Prepared {
    pub choose_mode: crate::comments::application::ChooseMode,
    pub factory: Arc<dyn ServerUseCaseFactory>,
    pub check_head: crate::diff::application::CheckHead,
    pub git_dir: PathBuf,
    pub common_dir: PathBuf,
    pub origin_project: Option<String>,
    pub branch: String,
    pub base: String,
}

pub struct ServeConfig {
    pub names: crate::review_sessions::application::RegisterReviewNames,
    pub preferences: ConfigUseCases,
    pub request: OpenRequest,
    pub port: u16,
    pub open_browser: bool,
    pub registry: Arc<Registry>,
    pub prepare: Prepare,
    pub attach_agent: fn(
        Arc<dyn crate::review_sessions::domain::SessionLinks>,
    ) -> crate::review_sessions::application::AttachAgent,
}

struct AppState {
    session: Arc<session::Session>,
    changes: broadcast::Sender<String>,
    stopping: signal::Receiver<bool>,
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
        // Git also consults the process cwd when opening an absolute repository.
        // The first checkout can disappear while another review is still open.
        std::env::set_current_dir("/")?;
        let runtime = tokio::runtime::Runtime::new().map_err(|e| Error::msg(e.to_string()))?;
        runtime.block_on(async move { serve(self.config).await })
    }
}

pub fn open_browser(_url: &str) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(_url).spawn();
}

async fn serve(config: ServeConfig) -> Result<()> {
    let registry = config.registry.clone();
    let (stopping, stops) = signal::channel(false);

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", config.port))
        .await
        .map_err(|source| Error::Listen {
            port: config.port,
            source,
        })?;
    let port = listener.local_addr()?.port();
    let entry = ServerEntry {
        port,
        pid: std::process::id(),
    };
    let asked = Arc::new(tokio::sync::Notify::new());
    let catalog =
        catalog::Catalog::start(config.names, entry.clone(), config.prepare, asked.clone());
    let first = catalog.open(config.request).await?;
    let url = first.url(port);
    let attach = (config.attach_agent)(Arc::new(catalog.clone()));
    let app = routes::router(catalog.clone(), entry.clone(), config.preferences, stops)
        .layer(axum::Extension(attach));
    registry.register(&entry)?;
    println!("farol is reading at {url}");
    if config.open_browser {
        open_browser(&url);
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
            catalog.shutdown();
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
