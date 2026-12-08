use std::collections::BTreeMap;
use std::sync::Arc;

use crate::error::Result;
use crate::lenses::domain::{ConfigPublished, LensCatalog, LensCatalogRepository};

/// One persisted catalog per operation, followed by publication of that exact snapshot.
#[derive(Clone)]
pub struct CatalogEdits {
    repository: Arc<dyn LensCatalogRepository>,
    publisher: Arc<dyn ConfigPublished>,
}

impl CatalogEdits {
    pub fn new(
        repository: Arc<dyn LensCatalogRepository>,
        publisher: Arc<dyn ConfigPublished>,
    ) -> Self {
        Self {
            repository,
            publisher,
        }
    }

    pub fn apply(&self, edit: impl FnOnce(&mut LensCatalog) -> Result<()>) -> Result<CatalogSaved> {
        let mut catalog = self.repository.read()?;
        edit(&mut catalog)?;
        self.save(catalog, BTreeMap::new(), BTreeMap::new())
    }

    pub fn batch(&self, drafts: Vec<super::CatalogDraft>) -> Result<CatalogSaved> {
        let previous = self.repository.read()?;
        let staged = Self::stage(previous.clone(), drafts)?;
        if staged.catalog == previous && !staged.errors.is_empty() {
            return Ok(staged);
        }
        self.save(staged.catalog, staged.errors, staged.created)
    }

    pub fn preview(&self, drafts: Vec<super::CatalogDraft>) -> Result<CatalogSaved> {
        Self::stage(self.repository.read()?, drafts)
    }

    fn stage(mut catalog: LensCatalog, drafts: Vec<super::CatalogDraft>) -> Result<CatalogSaved> {
        let mut errors = BTreeMap::new();
        let mut created = BTreeMap::new();
        let mut keys = std::collections::BTreeSet::new();
        if drafts.iter().any(|d| !keys.insert(&d.key)) {
            return Err(crate::error::Error::msg(
                "Each configuration draft needs a unique key.",
            ));
        }
        let mut drafts = drafts;
        drafts.sort_by_key(|d| d.change.order());
        for draft in drafts {
            let mut next = catalog.clone();
            match draft.change.apply(&mut next, &created) {
                Ok(id) => {
                    if let Some(id) = id {
                        created.insert(draft.key, id);
                    }
                    catalog = next;
                }
                Err(error) => {
                    errors.insert(draft.key, error.to_string());
                }
            }
        }
        Ok(CatalogSaved {
            catalog,
            errors,
            created,
            warning: None,
        })
    }

    fn save(
        &self,
        catalog: LensCatalog,
        errors: BTreeMap<String, String>,
        created: BTreeMap<String, String>,
    ) -> Result<CatalogSaved> {
        self.repository.write(&catalog)?;
        let warning = catalog
            .effective()
            .and_then(|effective| self.publisher.published(&effective))
            .err()
            .map(|e| format!("Configuration saved; skill refresh failed: {e}"));
        Ok(CatalogSaved {
            catalog,
            errors,
            created,
            warning,
        })
    }
}

pub struct CatalogSaved {
    pub catalog: LensCatalog,
    pub errors: BTreeMap<String, String>,
    pub created: BTreeMap<String, String>,
    pub warning: Option<String>,
}

impl CatalogSaved {
    pub fn require_published(self) -> Result<LensCatalog> {
        if let Some(warning) = self.warning {
            return Err(crate::error::Error::msg(warning));
        }
        Ok(self.catalog)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::application::{CatalogChange, CatalogDraft};
    use crate::lenses::domain::{HighlightId, HighlightSelection, LensGroup, LensId};
    use crate::testing::{InMemoryLensCatalog, catalog_edits};

    #[test]
    fn related_creation_is_order_independent_and_rejected_siblings_stay_separate() {
        let edits = catalog_edits(Arc::new(InMemoryLensCatalog::default()));
        let saved = edits
            .batch(vec![
                CatalogDraft {
                    key: "new-lens".into(),
                    change: CatalogChange::AddLens {
                        title: "Data flow".into(),
                        prompt: "Explain the flow".into(),
                        group: LensGroup::Block,
                        enabled: true,
                        highlights: vec![HighlightSelection {
                            highlight_id: HighlightId::parse("new-highlight").unwrap(),
                            additional_prompt: Some("Follow the write".into()),
                        }],
                    },
                },
                CatalogDraft {
                    key: "bad".into(),
                    change: CatalogChange::AddHighlight {
                        title: "".into(),
                        prompt: "Invalid".into(),
                        collapsed: false,
                    },
                },
                CatalogDraft {
                    key: "new-highlight".into(),
                    change: CatalogChange::AddHighlight {
                        title: "Write path".into(),
                        prompt: "Find the write".into(),
                        collapsed: true,
                    },
                },
            ])
            .unwrap();
        assert_eq!(
            saved.errors.len(),
            1,
            "one failed draft must not hide accepted siblings"
        );
        let lens = saved
            .catalog
            .require(&LensId::parse("data-flow").unwrap())
            .unwrap()
            .definition;
        assert_eq!(lens.highlights[0].highlight_id.as_str(), "write-path");
        assert_eq!(saved.created["new-lens"], "data-flow");
    }

    #[test]
    fn instruction_identity_tracks_prompts_but_not_titles_or_disclosure() {
        let mut catalog = LensCatalog::default();
        let lens = LensId::parse("summary").unwrap();
        let highlight = HighlightId::parse("focus").unwrap();
        let before = catalog.instructions_version(&lens).unwrap();
        catalog
            .update_highlight(&highlight, Some("Core"), None, Some(true))
            .unwrap();
        assert_eq!(before, catalog.instructions_version(&lens).unwrap());
        catalog
            .update_highlight(&highlight, None, Some("A new question"), None)
            .unwrap();
        assert_ne!(before, catalog.instructions_version(&lens).unwrap());
    }
}
