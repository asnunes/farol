use std::sync::Arc;

use crate::error::Result;
use crate::lenses::domain::{LensCatalog, LensCatalogRepository};

#[derive(Clone)]
pub struct ListLenses {
    catalog: Arc<dyn LensCatalogRepository>,
}

impl ListLenses {
    pub fn new(catalog: Arc<dyn LensCatalogRepository>) -> Self {
        Self { catalog }
    }

    pub fn execute(&self) -> Result<LensCatalog> {
        self.catalog.read()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::domain::LensId;
    use crate::testing::InMemoryLensCatalog;

    #[test]
    fn listing_keeps_disabled_lenses_available_for_editing_and_reenabling() {
        let mut catalog = LensCatalog::default();
        let id = LensId::parse("overview").unwrap();
        catalog.switch(&id, false).unwrap();
        catalog.update(&id, Some("My overview"), None).unwrap();
        let repository = Arc::new(InMemoryLensCatalog::with(catalog));

        let shown = ListLenses::new(repository).execute().unwrap();

        let entry = shown.require(&id).unwrap();
        assert!(
            !entry.enabled,
            "inspection must retain disabled entries instead of resolving only enabled lenses"
        );
        assert_eq!(entry.definition.title, "My overview");
    }
}
