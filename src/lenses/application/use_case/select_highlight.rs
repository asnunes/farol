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
