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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::application::CatalogEdits;
    use crate::lenses::domain::{LensCatalogRepository, LensGroup};
    use crate::testing::{FakeConfigPublisher, InMemoryLensCatalog};
    use std::sync::Arc;

    #[test]
    fn deleting_a_shipped_or_custom_lens_persists_and_publishes_its_removal() {
        for custom in [false, true] {
            let mut catalog = LensCatalog::default();
            let id = if custom {
                catalog
                    .add("Payments", LensGroup::Block, "Explain payment changes.")
                    .unwrap()
                    .id
            } else {
                LensId::parse("risk").unwrap()
            };
            let repository = Arc::new(InMemoryLensCatalog::with(catalog));
            let publisher = Arc::new(FakeConfigPublisher::default());
            let delete = DeleteLens::new(CatalogEdits::new(repository.clone(), publisher.clone()));

            let saved = delete.execute(&id).unwrap();

            assert!(
                saved.require(&id).is_err(),
                "the deleted lens must disappear from the returned catalog"
            );
            assert_eq!(
                repository.read().unwrap(),
                saved,
                "the removal must survive a reload"
            );
            assert_eq!(
                publisher.attempts(),
                vec![saved.effective().unwrap()],
                "installed skills must receive the same catalog that was saved"
            );
        }
    }

    #[test]
    fn deleting_an_unknown_lens_changes_neither_the_catalog_nor_the_installed_skills() {
        let repository = Arc::new(InMemoryLensCatalog::default());
        let before = repository.read().unwrap();
        let publisher = Arc::new(FakeConfigPublisher::default());
        let delete = DeleteLens::new(CatalogEdits::new(repository.clone(), publisher.clone()));

        let error = delete
            .execute(&LensId::parse("unknown").unwrap())
            .unwrap_err();

        assert!(
            error.to_string().contains("farol lens list"),
            "the refusal must explain how to find a valid lens: {error}"
        );
        assert_eq!(repository.read().unwrap(), before);
        assert!(
            publisher.attempts().is_empty(),
            "a rejected deletion must not refresh skills"
        );
    }

    #[test]
    fn a_failed_catalog_write_does_not_publish_the_deletion() {
        let repository = Arc::new(InMemoryLensCatalog::default().failing_writes("disk full"));
        let publisher = Arc::new(FakeConfigPublisher::default());
        let delete = DeleteLens::new(CatalogEdits::new(repository.clone(), publisher.clone()));
        let id = LensId::parse("risk").unwrap();

        let error = delete.execute(&id).unwrap_err();

        assert!(
            error.to_string().contains("disk full"),
            "the storage failure must reach the caller: {error}"
        );
        assert!(repository.read().unwrap().require(&id).is_ok());
        assert!(
            publisher.attempts().is_empty(),
            "skills must not reflect an unsaved deletion"
        );
    }

    #[test]
    fn a_failed_skill_refresh_reports_that_the_deletion_was_already_saved() {
        let repository = Arc::new(InMemoryLensCatalog::default());
        let publisher = Arc::new(FakeConfigPublisher::failing(
            "skills directory is read-only",
        ));
        let delete = DeleteLens::new(CatalogEdits::new(repository.clone(), publisher.clone()));
        let id = LensId::parse("risk").unwrap();

        let error = delete.execute(&id).unwrap_err();

        assert!(
            repository.read().unwrap().require(&id).is_err(),
            "publication failure does not undo the saved deletion"
        );
        assert!(
            error
                .to_string()
                .contains("Configuration saved; skill refresh failed"),
            "the caller must not be told the entire operation failed before saving: {error}"
        );
        assert!(error.to_string().contains("skills directory is read-only"));
        assert_eq!(publisher.attempts().len(), 1);
    }
}
