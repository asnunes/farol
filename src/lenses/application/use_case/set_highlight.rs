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
