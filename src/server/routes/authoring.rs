use super::{away, fail};
use crate::lenses::application::CatalogDraft;
use crate::server::ConfigUseCases;
use crate::server::view::{AuthoringSaved, AuthoringView, SkillPreviewView};
use axum::{Json, extract::State, response::IntoResponse};
use std::sync::Arc;

pub(super) async fn list(State(cases): State<Arc<ConfigUseCases>>) -> impl IntoResponse {
    match cases.list_lenses.execute() {
        Ok(catalog) => Json(AuthoringView::from(&catalog)).into_response(),
        Err(error) => fail(error),
    }
}

pub(super) async fn save(
    State(cases): State<Arc<ConfigUseCases>>,
    Json(drafts): Json<Vec<DraftInput>>,
) -> impl IntoResponse {
    away(move || {
        let mut parsed = Vec::new();
        let mut errors = std::collections::BTreeMap::new();
        for draft in drafts {
            match serde_json::from_value(draft.change) {
                Ok(change) => parsed.push(CatalogDraft {
                    key: draft.key,
                    change,
                }),
                Err(error) => {
                    errors.insert(draft.key, error.to_string());
                }
            }
        }
        let mut saved = cases.edit_catalog.execute(parsed)?;
        saved.errors.extend(errors);
        Ok(Json(AuthoringSaved::from(saved)).into_response())
    })
    .await
    .unwrap_or_else(fail)
}

pub(super) async fn preview(
    State(cases): State<Arc<ConfigUseCases>>,
    Json(drafts): Json<Vec<CatalogDraft>>,
) -> impl IntoResponse {
    away(move || {
        let staged = cases.edit_catalog.preview(drafts)?;
        if !staged.errors.is_empty() {
            return Err(crate::error::Error::msg(
                staged
                    .errors
                    .values()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n"),
            ));
        }
        Ok(Json(SkillPreviewView {
            markdown: cases.render_skill.execute(&staged.catalog)?,
        })
        .into_response())
    })
    .await
    .unwrap_or_else(fail)
}

#[derive(serde::Deserialize)]
pub(super) struct DraftInput {
    key: String,
    change: serde_json::Value,
}
