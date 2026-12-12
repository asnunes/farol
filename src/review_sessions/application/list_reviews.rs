use crate::error::Result;
use crate::review_sessions::domain::{ListedReview, ReviewRegistry};
use std::sync::Arc;

pub struct ListReviews {
    registry: Arc<dyn ReviewRegistry>,
}

impl ListReviews {
    pub fn new(registry: Arc<dyn ReviewRegistry>) -> Self {
        Self { registry }
    }

    pub fn execute(&self) -> Result<Vec<ListedReview>> {
        let mut rows = Vec::new();
        if let Some(server) = self.registry.primary()? {
            let port = server.port();
            rows.extend(
                server
                    .reviews()?
                    .into_iter()
                    .map(|review| ListedReview { port, review }),
            );
        }
        Ok(rows)
    }
}
