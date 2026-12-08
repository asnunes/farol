use crate::error::Result;
use crate::lenses::domain::{LensCatalog, LensId};

#[derive(Clone)]
pub struct EnableLens {
    catalog: crate::lenses::application::CatalogEdits,
}

impl EnableLens {
    pub fn new(catalog: crate::lenses::application::CatalogEdits) -> Self {
        Self { catalog }
    }

    pub fn execute(&self, id: &LensId) -> Result<LensCatalog> {
        self.catalog
            .apply(|catalog| {
                catalog.switch(id, true)?;
                Ok(())
            })?
            .require_published()
    }
}
