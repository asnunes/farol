//! What the browser asks for: every path, in one place, and the handlers in a
//! file per subject beside it.
//!
//! Handlers only: each one unpacks the request, calls one use case, and turns
//! the answer into a response. No business logic passes through here — that is
//! the point of the layer.

use std::sync::Arc;

use axum::Router;
use axum::extract::Request;
use axum::extract::State;
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::IntoResponse;
use axum::routing::{any, delete, get, post, put};

mod authoring;
mod batch;
mod catalog;
mod config;
mod github;
mod highlights;
mod lenses;
mod review;
mod threads;
mod watch;

use super::{AppState, assets, view};
use crate::error::Error;

#[derive(serde::Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct SendBody {
    recipient: Option<crate::agent::domain::Recipient>,
}

pub(super) fn review_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/review", get(review::review))
        .route("/file", get(review::file))
        .route("/lines", get(review::lines))
        .route("/viewed", post(review::viewed))
        .route("/lenses/seen", post(lenses::seen))
        .route(
            "/comments",
            get(threads::comments).post(threads::write_comment),
        )
        .route("/comments/{id}", delete(threads::close_comment))
        .route("/comments/{id}/send", post(threads::send_comment))
        .route("/comments/{id}/replies", post(threads::reply_comment))
        .route("/comments/{id}/generate", post(github::generate_pending))
        .route(
            "/comments/{id}/pending",
            post(github::write_pending)
                .put(github::edit_pending)
                .delete(github::remove_pending),
        )
        .route("/github", get(github::pull_request))
        .route("/github/review", post(github::submit_review))
        .route("/github/read", post(github::sync_read_marks))
        .route("/github/push", post(github::push_branch))
        .route("/github/pull", post(github::open_pull))
        .route("/github/pull/draft", post(github::generate_pull_draft))
        .route("/mode", put(github::choose_mode))
        .route_layer(middleware::from_fn_with_state(state.clone(), resolve))
        .route("/watch", get(watch::watch))
        .with_state(state)
}

pub(super) fn router(
    catalog: super::catalog::Catalog,
    identity: super::ServerEntry,
    preferences: super::ConfigUseCases,
    stopping: tokio::sync::watch::Receiver<bool>,
) -> Router {
    let port = identity.port;
    let global = Router::new()
        .route(
            "/api/config",
            get(config::get_config).put(config::set_config),
        )
        .route("/api/config/instructions", put(config::save_instructions))
        .route(
            "/api/config/agents/actions",
            put(config::save_agent_actions),
        )
        .route("/api/config/agents/logins", get(config::provider_logins))
        .route("/api/config/agents", get(config::agent_settings))
        .route(
            "/api/config/agents/actions/{id}",
            put(config::save_agent_action),
        )
        .route(
            "/api/config/agents/providers/{id}/refresh",
            post(config::refresh_provider),
        )
        .route("/api/config/{key}", delete(config::reset_config))
        .route(
            "/api/lenses",
            get(lenses::list).post(lenses::create).put(authoring::save),
        )
        .route("/api/lenses/{id}", put(lenses::save).delete(lenses::delete))
        .route(
            "/api/highlights",
            get(highlights::list).post(highlights::create),
        )
        .route(
            "/api/highlights/{id}",
            put(highlights::save).delete(highlights::delete),
        )
        .route("/api/authoring", get(authoring::list).put(authoring::save))
        .route("/api/authoring/skill", post(authoring::preview))
        .with_state(Arc::new(preferences));
    Router::new()
        .route("/health", get(move || async move { axum::Json(identity) }))
        .route("/api/sessions", get(catalog::list).post(catalog::open))
        .route("/api/sessions/watch", get(catalog::events))
        .route("/api/sessions/{sid}", delete(catalog::close))
        .route("/api/sessions/{sid}/{*tail}", any(catalog::dispatch))
        .route("/r/{repo}/w/{key}", get(catalog::redirect))
        .route("/api/{*path}", any(|| async { StatusCode::NOT_FOUND }))
        .with_state(catalog)
        .layer(axum::Extension(stopping))
        .merge(global)
        .fallback_service(
            get(assets::handler).layer(tower_http::compression::CompressionLayer::new()),
        )
        .layer(middleware::from_fn_with_state(
            port,
            super::local_request::local_request,
        ))
}

async fn resolve(
    State(state): State<Arc<AppState>>,
    mut request: Request,
    next: Next,
) -> axum::response::Response {
    match away(move || state.session.open()).await {
        Ok(super::ServerUseCases {
            reading,
            threads,
            github,
        }) => {
            let extensions = request.extensions_mut();
            extensions.insert(reading);
            extensions.insert(threads);
            extensions.insert(github);
            next.run(request).await
        }
        Err(e) => fail(e),
    }
}

/// Run synchronous repository work off the async request thread.
pub(super) async fn away<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    match tokio::task::spawn_blocking(work).await {
        Ok(result) => result,
        Err(e) => Err(Error::msg(format!("the request could not be run: {e}"))),
    }
}

/// A stale read mark can be offered again once the reader refreshes the review.
pub(super) fn fail(e: Error) -> axum::response::Response {
    let status = match e {
        Error::ReadContentChanged => StatusCode::CONFLICT,
        _ => StatusCode::BAD_REQUEST,
    };
    (status, e.to_string()).into_response()
}

#[cfg(test)]
pub(super) mod tests {
    //! Only what a request over the wire cannot reach.
    //!
    //! The routes themselves are exercised in `tests/server.rs`, against a real
    //! process: the browser talks to one, and the composition root and the
    //! store are part of what can break. What is left here needs a collaborator
    //! that fails, which no amount of driving the real binary can arrange.

    use super::*;
    use crate::server::ServerUseCases;
    use crate::server::SessionConfig;
    use crate::server::session::ReviewScopeInfo;
    use crate::testing::FakeDiffSource;
    use axum::body::Body;
    use axum::http::Request;
    use std::sync::Arc;
    use tower::ServiceExt as _;

    /// Who the server would say it is. Nothing under test here asks, but the
    /// router carries it.
    fn identity() -> ReviewScopeInfo {
        ReviewScopeInfo {
            root: std::path::PathBuf::from("/repo"),
            branch: "feature/x".into(),
            base: "main".into(),
        }
    }

    pub(in crate::server) fn session(
        cases: ServerUseCases,
        _root: &std::path::Path,
    ) -> super::super::session::Session {
        super::super::session::Session::new(
            Arc::new(crate::testing::FixedServerUseCases(cases)),
            SessionConfig::default(),
            identity(),
        )
    }

    #[tokio::test]
    async fn a_review_that_cannot_be_assembled_is_a_bad_request_not_a_silent_empty_page() {
        // If the progress store is unreadable the screen must say so rather
        // than render as though nothing had been read.
        let paths = ["a.rs"];
        let (_dir, mut ports) = crate::testing::fake_ports(&paths);
        let maps = Arc::new(crate::testing::InMemoryMapRepository::new());
        // A map has to exist, or the request fails looking for one and never
        // reaches the collaborator this test is about.
        crate::testing::services(FakeDiffSource::with_paths(&paths), maps.clone())
            .editor
            .edit(|_| Ok::<_, crate::map::domain::MapError>(()))
            .unwrap();
        ports.maps = maps;
        ports.progress = Arc::new(crate::testing::BrokenProgressRepository);
        let use_cases = crate::testing::serve(&ports);
        let state = Arc::new(AppState {
            session: Arc::new(session(use_cases, _dir.path())),
            changes: tokio::sync::broadcast::channel(16).0,
            stopping: tokio::sync::watch::channel(false).1,
        });

        let response = review_router(state)
            .oneshot(
                Request::builder()
                    .header("host", "127.0.0.1:4600")
                    .uri("/review")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
