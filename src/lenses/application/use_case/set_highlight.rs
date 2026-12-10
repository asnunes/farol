use crate::error::Result;
use crate::lenses::application::{CatalogEdits, CatalogSaved};
use crate::lenses::domain::HighlightId;

#[derive(Clone)]
pub struct SetHighlight(pub CatalogEdits);

impl SetHighlight {
    pub fn execute(
        &self,
        id: &HighlightId,
        title: Option<&str>,
        prompt: Option<&str>,
        collapsed: Option<bool>,
    ) -> Result<CatalogSaved> {
        self.0
            .apply(|catalog| catalog.update_highlight(id, title, prompt, collapsed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::domain::{LensCatalogRepository, LensId};
    use crate::testing::{FakeConfigPublisher, InMemoryLensCatalog};
    use std::sync::Arc;

    #[test]
    fn editing_a_global_highlight_saves_and_publishes_the_new_definition() {
        let repository = Arc::new(InMemoryLensCatalog::default());
        let publisher = Arc::new(FakeConfigPublisher::default());
        let update = SetHighlight(CatalogEdits::new(repository.clone(), publisher.clone()));
        let id = HighlightId::parse("focus").unwrap();
        let before = repository
            .read()
            .unwrap()
            .instructions_version(&LensId::parse("summary").unwrap())
            .unwrap();

        let saved = update
            .execute(
                &id,
                Some("Core behavior"),
                Some("Explain the decisive condition."),
                Some(true),
            )
            .unwrap();

        let stored = repository.read().unwrap();
        let highlight = stored.highlight(&id).unwrap();
        assert_eq!(highlight.title, "Core behavior");
        assert_eq!(highlight.prompt, "Explain the decisive condition.");
        assert!(highlight.collapsed);
        assert_ne!(
            stored
                .instructions_version(&LensId::parse("summary").unwrap())
                .unwrap(),
            before,
            "a changed global prompt must reach the lenses that select it"
        );
        assert_eq!(
            publisher.attempts(),
            vec![saved.catalog.effective().unwrap()]
        );
    }

    #[test]
    fn a_failed_skill_refresh_returns_the_saved_highlight_with_a_warning() {
        let repository = Arc::new(InMemoryLensCatalog::default());
        let update = SetHighlight(CatalogEdits::new(
            repository.clone(),
            Arc::new(FakeConfigPublisher::failing("destination unavailable")),
        ));
        let id = HighlightId::parse("focus").unwrap();

        let saved = update
            .execute(&id, Some("Core behavior"), None, None)
            .unwrap();

        assert_eq!(
            repository.read().unwrap().highlight(&id).unwrap().title,
            "Core behavior"
        );
        assert!(
            saved
                .warning
                .as_deref()
                .unwrap()
                .contains("Configuration saved; skill refresh failed"),
            "the saved configuration and refresh failure must be distinguishable"
        );
    }
}
