use crate::error::Result;
use crate::lenses::domain::{LensCatalog, LensId};

#[derive(Clone)]
pub struct DisableLens {
    catalog: crate::lenses::application::CatalogEdits,
}

impl DisableLens {
    pub fn new(catalog: crate::lenses::application::CatalogEdits) -> Self {
        Self { catalog }
    }

    pub fn execute(&self, id: &LensId) -> Result<LensCatalog> {
        self.catalog
            .apply(|catalog| {
                catalog.switch(id, false)?;
                Ok(())
            })?
            .require_published()
    }
}
