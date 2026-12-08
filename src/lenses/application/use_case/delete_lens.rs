use crate::error::Result;
use crate::lenses::domain::{LensCatalog, LensId};

/// Remove a lens for good, one farol ships included.
#[derive(Clone)]
pub struct DeleteLens {
    catalog: crate::lenses::application::CatalogEdits,
}

impl DeleteLens {
    pub fn new(catalog: crate::lenses::application::CatalogEdits) -> Self {
        Self { catalog }
    }

    pub fn execute(&self, id: &LensId) -> Result<LensCatalog> {
        self.catalog
            .apply(|catalog| {
                catalog.delete(id)?;
                Ok(())
            })?
            .require_published()
    }
}
