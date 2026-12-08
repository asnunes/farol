use crate::lenses::application::CatalogSaved;
use crate::lenses::domain::{LensCatalog, LensGroup};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AuthoringView {
    pub lenses: Vec<AuthoringLens>,
    pub highlights: Vec<AuthoringHighlight>,
    pub problems: Vec<String>,
}

impl From<&LensCatalog> for AuthoringView {
    fn from(catalog: &LensCatalog) -> Self {
        Self {
            lenses: catalog
                .all()
                .into_iter()
                .map(|entry| AuthoringLens {
                    id: entry.definition.id.to_string(),
                    title: entry.definition.title,
                    group: entry.definition.group,
                    prompt: entry.definition.prompt,
                    enabled: entry.enabled,
                    highlights: entry
                        .definition
                        .highlights
                        .into_iter()
                        .map(|s| AuthoringSelection {
                            highlight_id: s.highlight_id.to_string(),
                            additional_prompt: s.additional_prompt,
                        })
                        .collect(),
                })
                .collect(),
            highlights: catalog
                .highlights()
                .into_iter()
                .map(|h| AuthoringHighlight {
                    id: h.id.to_string(),
                    title: h.title,
                    prompt: h.prompt,
                    collapsed: h.collapsed,
                })
                .collect(),
            problems: catalog.problems(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AuthoringLens {
    pub id: String,
    pub title: String,
    pub group: LensGroup,
    pub prompt: String,
    pub enabled: bool,
    pub highlights: Vec<AuthoringSelection>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AuthoringSelection {
    pub highlight_id: String,
    pub additional_prompt: Option<String>,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AuthoringHighlight {
    pub id: String,
    pub title: String,
    pub prompt: String,
    pub collapsed: bool,
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AuthoringSaved {
    pub resource: AuthoringView,
    pub errors: std::collections::BTreeMap<String, String>,
    pub created: std::collections::BTreeMap<String, String>,
    pub warning: Option<String>,
}

impl From<CatalogSaved> for AuthoringSaved {
    fn from(saved: CatalogSaved) -> Self {
        Self {
            resource: AuthoringView::from(&saved.catalog),
            errors: saved.errors,
            created: saved.created,
            warning: saved.warning,
        }
    }
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct SkillPreviewView {
    pub markdown: String,
}
