use axum::extract::{Path, Request, State};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Redirect, Response, Sse, sse::Event};
use axum::{Extension, Json};
use tokio::sync::watch;
use tower::ServiceExt;

use crate::review_sessions::presentation::ReviewInfo;
use crate::server::{OpenRequest, catalog::Catalog};

pub(super) async fn list(State(catalog): State<Catalog>) -> Json<Vec<ReviewInfo>> {
    Json(catalog.list())
}

pub(super) async fn open(
    State(catalog): State<Catalog>,
    Json(request): Json<OpenRequest>,
) -> Response {
    match catalog.open(request).await {
        Ok(info) => Json(info).into_response(),
        Err(e) => super::fail(e),
    }
}

pub(super) async fn connect(
    Extension(attach): Extension<crate::review_sessions::application::AttachAgent>,
    Path(id): Path<String>,
    Json(agent): Json<crate::agent::domain::AgentAddress>,
) -> Response {
    match attach.execute(&id, agent) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => super::fail(e),
    }
}

pub(super) async fn close(State(catalog): State<Catalog>, Path(id): Path<String>) -> Response {
    match catalog.close(id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => super::fail(e),
    }
}

pub(super) async fn redirect(
    State(catalog): State<Catalog>,
    Path((repo, key)): Path<(String, String)>,
) -> Response {
    match catalog
        .list()
        .into_iter()
        .find(|s| s.repo == repo && s.key == key)
    {
        Some(s) => Redirect::temporary(&s.path()).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            "Review closed. Run farol open in the worktree.",
        )
            .into_response(),
    }
}

pub(super) async fn dispatch(
    State(catalog): State<Catalog>,
    Path((sid, _)): Path<(String, String)>,
    request: Request,
) -> Response {
    let Some(router) = catalog.router_for(&sid) else {
        return (
            StatusCode::NOT_FOUND,
            "Review closed. Run farol open in the worktree.",
        )
            .into_response();
    };
    let (parts, body) = request.into_parts();
    let target = parts
        .uri
        .path_and_query()
        .unwrap()
        .as_str()
        .splitn(5, '/')
        .nth(4)
        .unwrap_or("");
    let mut inner = Request::new(body);
    *inner.uri_mut() = format!("/{target}")
        .parse::<Uri>()
        .expect("already parsed request target");
    *inner.method_mut() = parts.method;
    *inner.headers_mut() = parts.headers;
    router.oneshot(inner).await.unwrap()
}

pub(super) async fn events(
    State(mut catalog): State<Catalog>,
    Extension(mut stopping): Extension<watch::Receiver<bool>>,
) -> impl IntoResponse {
    let mut notices = catalog.subscribe();
    let stream = async_stream::stream! {
        let mut previous = None;
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(2));
        loop {
            let rows = catalog.list();
            if previous.as_ref() != Some(&rows) {
                let event = Event::default().event("catalog").json_data(&rows).expect("serializable catalog");
                previous = Some(rows);
                yield Ok::<_,std::convert::Infallible>(event);
            }
            tokio::select! {
                Ok(notice) = notices.recv() => {
                    yield Ok(Event::default().event("nudge").json_data(notice).expect("serializable notice"));
                },
                result = catalog.changed() => if result.is_err() { break; },
                _ = tick.tick() => {},
                _ = stopping.changed() => break,
            }
        }
    };
    Sse::new(stream).keep_alive(Default::default())
}
