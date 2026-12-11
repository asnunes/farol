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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::application::CatalogEdits;
    use crate::lenses::domain::LensCatalogRepository;
    use crate::testing::{FakeConfigPublisher, InMemoryLensCatalog};
    use std::sync::Arc;

    #[test]
    fn disabling_a_lens_preserves_its_definition_and_updates_persisted_and_published_state() {
        let id = LensId::parse("summary").unwrap();
        let mut initial = LensCatalog::default();
        initial
            .update(&id, Some("My summary"), Some("Explain the behavior."))
            .unwrap();
        initial.switch(&id, true).unwrap();
        let definition = initial.require(&id).unwrap().definition;
        let repository = Arc::new(InMemoryLensCatalog::with(initial));
        let publisher = Arc::new(FakeConfigPublisher::default());
        let operation = DisableLens::new(CatalogEdits::new(repository.clone(), publisher.clone()));

        let saved = operation.execute(&id).unwrap();

        assert!(!saved.require(&id).unwrap().enabled);
        assert_eq!(
            saved.require(&id).unwrap().definition,
            definition,
            "changing the switch must not reset the prompt or selected highlights"
        );
        assert_eq!(repository.read().unwrap(), saved);
        assert_eq!(
            publisher.attempts(),
            vec![saved.effective().unwrap()],
            "the generated skill must follow the persisted switch"
        );
    }
}
