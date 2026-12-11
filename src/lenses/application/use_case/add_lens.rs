use crate::error::Result;
use crate::lenses::domain::{LensCatalog, LensGroup};

/// A lens the user made, at the end of its group.
#[derive(Clone)]
pub struct AddLens {
    catalog: crate::lenses::application::CatalogEdits,
}

impl AddLens {
    pub fn new(catalog: crate::lenses::application::CatalogEdits) -> Self {
        Self { catalog }
    }

    pub fn execute(&self, title: &str, group: LensGroup, prompt: &str) -> Result<LensCatalog> {
        self.catalog
            .apply(|catalog| {
                catalog.add(title, group, prompt)?;
                Ok(())
            })?
            .require_published()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::domain::LensCatalogRepository;
    use crate::testing::InMemoryLensCatalog;
    use std::sync::Arc;

    #[test]
    fn an_added_lens_is_there_the_next_time_the_catalog_is_read() {
        let repo = Arc::new(InMemoryLensCatalog::default());

        AddLens::new(crate::testing::catalog_edits(repo.clone()))
            .execute("Migrations", LensGroup::File, "What each migration does.")
            .unwrap();

        let ids: Vec<_> = repo
            .read()
            .unwrap()
            .all()
            .into_iter()
            .map(|e| e.definition.id.to_string())
            .collect();
        assert!(ids.contains(&"migrations".to_string()), "{ids:?}");
    }
}
