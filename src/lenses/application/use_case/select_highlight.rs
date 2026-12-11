use crate::error::Result;
use crate::lenses::application::{CatalogEdits, CatalogSaved};
use crate::lenses::domain::{HighlightId, HighlightSelection, LensId};

#[derive(Clone)]
pub struct SelectHighlight(pub CatalogEdits);

impl SelectHighlight {
    pub fn execute(
        &self,
        lens: &LensId,
        highlight: &HighlightId,
        selected: bool,
        additional_prompt: Option<String>,
    ) -> Result<CatalogSaved> {
        self.0.apply(|catalog| {
            let mut selections = catalog.require(lens)?.definition.highlights;
            selections.retain(|s| &s.highlight_id != highlight);
            if selected {
                catalog.highlight(highlight)?;
                selections.push(HighlightSelection {
                    highlight_id: highlight.clone(),
                    additional_prompt,
                });
            }
            catalog.configure(lens, None, Some(selections))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lenses::domain::{LensCatalog, LensCatalogRepository};
    use crate::testing::{FakeConfigPublisher, InMemoryLensCatalog};
    use std::sync::Arc;

    #[test]
    fn selecting_again_updates_the_guidance_without_duplicating_or_losing_other_highlights() {
        let repository = Arc::new(InMemoryLensCatalog::default());
        let publisher = Arc::new(FakeConfigPublisher::default());
        let select = SelectHighlight(CatalogEdits::new(repository.clone(), publisher.clone()));
        let lens = LensId::parse("summary").unwrap();
        let smell = HighlightId::parse("smell").unwrap();
        select
            .execute(&lens, &smell, true, Some("First instruction".into()))
            .unwrap();

        let saved = select
            .execute(
                &lens,
                &smell,
                true,
                Some("Look for duplicated rules".into()),
            )
            .unwrap();

        let selections = saved.catalog.require(&lens).unwrap().definition.highlights;
        assert_eq!(
            selections.len(),
            2,
            "focus must remain and smell must appear exactly once"
        );
        assert_eq!(selections[0].highlight_id.as_str(), "focus");
        assert_eq!(
            selections[1].additional_prompt.as_deref(),
            Some("Look for duplicated rules")
        );
        assert_eq!(repository.read().unwrap(), saved.catalog);
        assert_eq!(
            publisher.attempts().last(),
            Some(&saved.catalog.effective().unwrap())
        );
    }

    #[test]
    fn removing_a_selection_preserves_the_global_highlight_and_other_selections() {
        let repository = Arc::new(InMemoryLensCatalog::default());
        let select = SelectHighlight(crate::testing::catalog_edits(repository.clone()));
        let lens = LensId::parse("summary").unwrap();
        let smell = HighlightId::parse("smell").unwrap();
        select.execute(&lens, &smell, true, None).unwrap();

        select.execute(&lens, &smell, false, None).unwrap();

        let saved = repository.read().unwrap();
        let selections = saved.require(&lens).unwrap().definition.highlights;
        assert_eq!(selections.len(), 1);
        assert_eq!(selections[0].highlight_id.as_str(), "focus");
        assert!(
            saved.highlight(&smell).is_ok(),
            "removing a lens selection must not delete a shared definition"
        );
    }

    #[test]
    fn selecting_an_unknown_highlight_preserves_the_catalog_and_does_not_publish() {
        let repository = Arc::new(InMemoryLensCatalog::default());
        let publisher = Arc::new(FakeConfigPublisher::default());
        let select = SelectHighlight(CatalogEdits::new(repository.clone(), publisher.clone()));

        let error = select
            .execute(
                &LensId::parse("summary").unwrap(),
                &HighlightId::parse("missing").unwrap(),
                true,
                None,
            )
            .err()
            .expect("an unknown highlight must be refused");

        assert!(
            error.to_string().contains("missing"),
            "the invalid selection must be identified: {error}"
        );
        assert_eq!(repository.read().unwrap(), LensCatalog::default());
        assert!(publisher.attempts().is_empty());
    }
}
