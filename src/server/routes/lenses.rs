//! The lens catalog, read and changed from Settings.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::response::IntoResponse;
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};

use super::super::ConfigUseCases;
use super::{away, fail};
use crate::error::Result;
use crate::lenses::domain::{LensCatalog, LensGroup, LensId, LensTarget};
use crate::server::ReadingCases;

pub(super) async fn list(State(state): State<Arc<ConfigUseCases>>) -> impl IntoResponse {
    answer(state.list_lenses.execute())
}

pub(super) async fn create(
    State(state): State<Arc<ConfigUseCases>>,
    Json(body): Json<CreateBody>,
) -> impl IntoResponse {
    let group = match LensGroup::parse(&body.group) {
        Ok(group) => group,
        Err(e) => return fail(e.into()),
    };
    let result = state
        .edit_catalog
        .execute(vec![crate::lenses::application::CatalogDraft {
            key: "lens".into(),
            change: crate::lenses::application::CatalogChange::AddLens {
                title: body.title,
                group,
                prompt: body.prompt,
                enabled: body.enabled.unwrap_or(true),
                highlights: body.highlights.unwrap_or_default(),
            },
        }]);
    answer(result.and_then(|saved| {
        if let Some(error) = saved.errors.values().next() {
            return Err(crate::error::Error::msg(error.clone()));
        }
        saved.require_published()
    }))
}

/// Title, prompt and on/off, each only when sent: the panel saves a switch on
/// its own and the words on their own.
pub(super) async fn save(
    State(state): State<Arc<ConfigUseCases>>,
    Path(id): Path<String>,
    Json(body): Json<SaveBody>,
) -> impl IntoResponse {
    let id = match LensId::parse(&id) {
        Ok(id) => id,
        Err(e) => return fail(e.into()),
    };
    answer(state.update_lens.execute(
        &id,
        body.title.as_deref(),
        body.prompt.as_deref(),
        body.enabled,
        body.group,
        body.highlights,
    ))
}

pub(super) async fn delete(
    State(state): State<Arc<ConfigUseCases>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match LensId::parse(&id) {
        Ok(id) => answer(state.delete_lens.execute(&id)),
        Err(e) => fail(e.into()),
    }
}

/// The reader marking a lens as seen, or taking the mark back.
pub(super) async fn seen(
    Extension(cases): Extension<ReadingCases>,
    Json(body): Json<SeenBody>,
) -> impl IntoResponse {
    let id = match LensId::parse(&body.lens) {
        Ok(id) => id,
        Err(e) => return fail(e.into()),
    };
    let at = super::review::now();
    away(move || {
        cases.see_lens.execute(
            &id,
            &body.target,
            body.seen,
            body.content_version.as_deref().unwrap_or_default(),
            &at,
        )?;
        super::review::reading(&cases)
    })
    .await
    .unwrap_or_else(fail)
}

/// Every change answers with the catalog as it now stands, so the panel
/// redraws from the server rather than guessing.
fn answer(outcome: Result<LensCatalog>) -> axum::response::Response {
    match outcome {
        Ok(catalog) => Json(CatalogView::from(&catalog)).into_response(),
        Err(e) => fail(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SeenBody {
    #[serde(rename = "contentVersion")]
    content_version: Option<String>,
    lens: String,
    target: LensTarget,
    seen: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreateBody {
    enabled: Option<bool>,
    highlights: Option<Vec<crate::lenses::domain::HighlightSelection>>,
    title: String,
    group: String,
    prompt: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SaveBody {
    group: Option<LensGroup>,
    highlights: Option<Vec<crate::lenses::domain::HighlightSelection>>,
    title: Option<String>,
    prompt: Option<String>,
    enabled: Option<bool>,
}

#[derive(Serialize)]
struct CatalogView {
    lenses: Vec<LensRow>,
}

impl From<&LensCatalog> for CatalogView {
    fn from(catalog: &LensCatalog) -> Self {
        Self {
            lenses: catalog
                .all()
                .into_iter()
                .map(|entry| LensRow {
                    id: entry.definition.id.to_string(),
                    title: entry.definition.title,
                    group: entry.definition.group,
                    prompt: entry.definition.prompt,
                    enabled: entry.enabled,
                    highlights: entry.definition.highlights,
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct LensRow {
    id: String,
    title: String,
    group: LensGroup,
    prompt: String,
    enabled: bool,
    highlights: Vec<crate::lenses::domain::HighlightSelection>,
}
