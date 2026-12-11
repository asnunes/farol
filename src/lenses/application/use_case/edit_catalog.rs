use std::collections::BTreeMap;

use crate::error::Result;
use crate::lenses::application::{CatalogEdits, CatalogSaved};
use crate::lenses::domain::{HighlightId, HighlightSelection, LensCatalog, LensGroup, LensId};
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub struct EditCatalog(pub CatalogEdits);

impl EditCatalog {
    pub fn preview(&self, drafts: Vec<CatalogDraft>) -> Result<CatalogSaved> {
        self.0.preview(drafts)
    }

    pub fn execute(&self, drafts: Vec<CatalogDraft>) -> Result<CatalogSaved> {
        self.0.batch(drafts)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CatalogDraft {
    pub key: String,
    pub change: CatalogChange,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum CatalogChange {
    AddHighlight {
        title: String,
        prompt: String,
        collapsed: bool,
    },
    EditHighlight {
        id: HighlightId,
        title: String,
        prompt: String,
        collapsed: bool,
    },
    RemoveHighlight {
        id: HighlightId,
    },
    AddLens {
        title: String,
        prompt: String,
        group: LensGroup,
        enabled: bool,
        highlights: Vec<HighlightSelection>,
    },
    EditLens {
        id: LensId,
        title: String,
        prompt: String,
        group: LensGroup,
        enabled: bool,
        highlights: Vec<HighlightSelection>,
    },
    RemoveLens {
        id: LensId,
    },
}

impl CatalogChange {
    pub(crate) fn order(&self) -> u8 {
        match self {
            Self::AddHighlight { .. } | Self::EditHighlight { .. } => 0,
            Self::RemoveHighlight { .. } => 2,
            _ => 1,
        }
    }

    pub(crate) fn apply(
        self,
        catalog: &mut LensCatalog,
        created: &BTreeMap<String, String>,
    ) -> Result<Option<String>> {
        let resolve = |selections: Vec<HighlightSelection>| -> Result<Vec<HighlightSelection>> {
            selections
                .into_iter()
                .map(|mut selection| {
                    if let Some(id) = created.get(selection.highlight_id.as_str()) {
                        selection.highlight_id = HighlightId::parse(id)?;
                    }
                    Ok(selection)
                })
                .collect()
        };
        match self {
            Self::AddHighlight {
                title,
                prompt,
                collapsed,
            } => {
                return catalog
                    .add_highlight(&title, &prompt, collapsed)
                    .map(|id| Some(id.to_string()));
            }
            Self::EditHighlight {
                id,
                title,
                prompt,
                collapsed,
            } => catalog.update_highlight(&id, Some(&title), Some(&prompt), Some(collapsed))?,
            Self::RemoveHighlight { id } => catalog.delete_highlight(&id)?,
            Self::AddLens {
                title,
                prompt,
                group,
                enabled,
                highlights,
            } => {
                let lens = catalog.add(&title, group, &prompt)?;
                catalog.configure(&lens.id, None, Some(resolve(highlights)?))?;
                catalog.switch(&lens.id, enabled)?;
                return Ok(Some(lens.id.to_string()));
            }
            Self::EditLens {
                id,
                title,
                prompt,
                group,
                enabled,
                highlights,
            } => {
                catalog.update(&id, Some(&title), Some(&prompt))?;
                catalog.configure(&id, Some(group), Some(resolve(highlights)?))?;
                catalog.switch(&id, enabled)?;
            }
            Self::RemoveLens { id } => catalog.delete(&id)?,
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::domain::LensCatalogRepository;
    use crate::testing::{FakeConfigPublisher, InMemoryLensCatalog};
    use std::sync::Arc;

    #[test]
    fn preview_returns_the_edited_catalog_without_saving_or_refreshing_skills() {
        let repository = Arc::new(InMemoryLensCatalog::default());
        let publisher = Arc::new(FakeConfigPublisher::default());
        let edit = EditCatalog(CatalogEdits::new(repository.clone(), publisher.clone()));
        let id = LensId::parse("risk").unwrap();

        let preview = edit
            .preview(vec![CatalogDraft {
                key: "remove-risk".into(),
                change: CatalogChange::RemoveLens { id: id.clone() },
            }])
            .unwrap();

        assert!(
            preview.catalog.require(&id).is_err(),
            "the preview must show the proposed removal"
        );
        assert!(
            repository.read().unwrap().require(&id).is_ok(),
            "preview must not commit the removal"
        );
        assert!(publisher.attempts().is_empty());
    }

    #[test]
    fn saving_reports_a_rejected_draft_while_persisting_and_publishing_the_valid_one() {
        let repository = Arc::new(InMemoryLensCatalog::default());
        let publisher = Arc::new(FakeConfigPublisher::default());
        let edit = EditCatalog(CatalogEdits::new(repository.clone(), publisher.clone()));
        let risk = LensId::parse("risk").unwrap();

        let saved = edit
            .execute(vec![
                CatalogDraft {
                    key: "bad".into(),
                    change: CatalogChange::RemoveLens {
                        id: LensId::parse("missing").unwrap(),
                    },
                },
                CatalogDraft {
                    key: "remove-risk".into(),
                    change: CatalogChange::RemoveLens { id: risk.clone() },
                },
            ])
            .unwrap();

        assert_eq!(
            saved.errors.keys().cloned().collect::<Vec<_>>(),
            vec!["bad"]
        );
        assert!(repository.read().unwrap().require(&risk).is_err());
        assert_eq!(repository.read().unwrap(), saved.catalog);
        assert_eq!(
            publisher.attempts(),
            vec![saved.catalog.effective().unwrap()],
            "only the accepted final catalog should reach installed skills"
        );
    }
}
