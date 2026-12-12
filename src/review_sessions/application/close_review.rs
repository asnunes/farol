use crate::error::Result;
use crate::review_sessions::domain::{ReviewRegistry, SessionError};
use std::sync::Arc;

pub struct CloseReview {
    registry: Arc<dyn ReviewRegistry>,
}

impl CloseReview {
    pub fn new(registry: Arc<dyn ReviewRegistry>) -> Self {
        Self { registry }
    }

    pub fn execute(&self, label: &str) -> Result<()> {
        if let Some(server) = self.registry.primary()?
            && let Some(review) = server.reviews()?.into_iter().find(|r| r.label() == label)
        {
            return server.close_review(&review.id);
        }
        Err(SessionError::UnknownReview(label.into()).into())
    }
}
