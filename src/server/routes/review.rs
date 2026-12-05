//! The review itself: the map as the screen draws it, a file's diff, the lines
//! between hunks, and what has been read.

use axum::extract::Query;
use axum::response::IntoResponse;
use axum::{Extension, Json};
use serde::Deserialize;

use super::{away, fail, view};
use crate::server::ReadingCases;

/// Everything the screen needs to draw itself, in one call.
pub(super) async fn review(Extension(cases): Extension<ReadingCases>) -> impl IntoResponse {
    away(move || reading(&cases)).await.unwrap_or_else(fail)
}

#[derive(Deserialize)]
pub(super) struct PathQuery {
    path: String,
}

pub(super) async fn file(
    Extension(cases): Extension<ReadingCases>,
    Query(q): Query<PathQuery>,
) -> impl IntoResponse {
    away(move || {
        let diff = cases.file_diff.execute(&q.path)?;
        Ok(Json(view::FileDiffView::of(&diff)).into_response())
    })
    .await
    .unwrap_or_else(fail)
}

#[derive(Deserialize)]
pub(super) struct RangeQuery {
    path: String,
    from: u32,
    to: u32,
}

/// A stretch of the file the diff never printed, for the reader opening a gap.
///
/// Text and nothing else: which line each string is, and which line it was
/// before the change, the page works out from the hunks it already has.
pub(super) async fn lines(
    Extension(cases): Extension<ReadingCases>,
    Query(q): Query<RangeQuery>,
) -> impl IntoResponse {
    away(move || {
        let lines = cases.file_lines.execute(&q.path, q.from, q.to)?;
        Ok(Json(view::LinesView { lines }).into_response())
    })
    .await
    .unwrap_or_else(fail)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ViewedBody {
    content_version: String,
    path: String,
    viewed: bool,
}

pub(super) async fn viewed(
    Extension(cases): Extension<ReadingCases>,
    Json(body): Json<ViewedBody>,
) -> impl IntoResponse {
    away(move || {
        if body.viewed {
            cases
                .mark_viewed
                .execute(&body.path, &body.content_version, &now())?;
        } else {
            cases
                .unmark_viewed
                .execute(&body.path, &body.content_version)?;
        }
        reading(&cases)
    })
    .await
    .unwrap_or_else(fail)
}

pub(super) fn reading(cases: &ReadingCases) -> crate::error::Result<axum::response::Response> {
    let (snapshot, lenses) = cases.review.execute()?;
    Ok(Json(view::ReviewView::build(&snapshot, &lenses)).into_response())
}

pub(super) fn now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    secs.to_string()
}
