use super::{away, fail};
use crate::lenses::application::{CatalogChange, CatalogDraft, CatalogSaved};
use crate::lenses::domain::HighlightId;
use crate::server::{
    ConfigUseCases,
    view::{AuthoringSaved, AuthoringView},
};
use axum::{
    Json,
    extract::{Path, State},
    response::IntoResponse,
};
use serde::Deserialize;
use std::sync::Arc;

pub(super) async fn list(State(cases): State<Arc<ConfigUseCases>>) -> impl IntoResponse {
    match cases.list_lenses.execute() {
        Ok(catalog) => Json(AuthoringView::from(&catalog).highlights).into_response(),
        Err(error) => fail(error),
    }
}
pub(super) async fn create(
    State(cases): State<Arc<ConfigUseCases>>,
    Json(body): Json<CreateHighlight>,
) -> impl IntoResponse {
    away(move || {
        response(cases.edit_catalog.execute(vec![CatalogDraft {
            key: "highlight".into(),
            change: CatalogChange::AddHighlight {
                title: body.title,
                prompt: body.prompt,
                collapsed: body.collapsed,
            },
        }])?)
    })
    .await
    .unwrap_or_else(fail)
}
pub(super) async fn save(
    State(cases): State<Arc<ConfigUseCases>>,
    Path(id): Path<String>,
    Json(body): Json<EditHighlight>,
) -> impl IntoResponse {
    away(move || {
        response(cases.set_highlight.execute(
            &HighlightId::parse(&id)?,
            body.title.as_deref(),
            body.prompt.as_deref(),
            body.collapsed,
        )?)
    })
    .await
    .unwrap_or_else(fail)
}
pub(super) async fn delete(
    State(cases): State<Arc<ConfigUseCases>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    away(move || {
        response(cases.edit_catalog.execute(vec![CatalogDraft {
            key: id.clone(),
            change: CatalogChange::RemoveHighlight {
                id: HighlightId::parse(&id)?,
            },
        }])?)
    })
    .await
    .unwrap_or_else(fail)
}
fn response(saved: CatalogSaved) -> crate::error::Result<axum::response::Response> {
    if let Some(error) = saved.errors.values().next() {
        return Err(crate::error::Error::msg(error.clone()));
    }
    Ok(Json(AuthoringSaved::from(saved)).into_response())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreateHighlight {
    title: String,
    prompt: String,
    collapsed: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EditHighlight {
    title: Option<String>,
    prompt: Option<String>,
    collapsed: Option<bool>,
}
