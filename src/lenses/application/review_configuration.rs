use crate::error::{Error, Result};
use crate::lenses::domain::{LensCatalog, LensCatalogRepository, ReviewDefinitions};
use std::sync::Arc;

pub struct ReviewConfiguration {
    personal: Arc<dyn LensCatalogRepository>,
    imported: Arc<dyn ReviewDefinitions>,
}

impl ReviewConfiguration {
    pub fn new(
        personal: Arc<dyn LensCatalogRepository>,
        imported: Arc<dyn ReviewDefinitions>,
    ) -> Self {
        Self { personal, imported }
    }
}

impl LensCatalogRepository for ReviewConfiguration {
    fn read(&self) -> Result<LensCatalog> {
        match self.imported.load()? {
            Some(catalog) => LensCatalog::from_effective(&catalog),
            None => self.personal.read(),
        }
    }
    fn write(&self, _: &LensCatalog) -> Result<()> {
        Err(Error::msg(
            "Review definitions belong to their author. Edit personal configuration through Settings or import an updated report.",
        ))
    }
}
