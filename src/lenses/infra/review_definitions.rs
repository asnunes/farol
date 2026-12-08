use crate::error::Result;
use crate::lenses::domain::{EffectiveCatalog, ReviewDefinitions};
use crate::shared::paths::write_json;
use std::path::PathBuf;

pub struct JsonReviewDefinitions {
    path: PathBuf,
}

impl JsonReviewDefinitions {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl ReviewDefinitions for JsonReviewDefinitions {
    fn load(&self) -> Result<Option<EffectiveCatalog>> {
        match std::fs::read(&self.path) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn save(&self, definitions: &EffectiveCatalog) -> Result<()> {
        std::fs::create_dir_all(self.path.parent().expect("definition directory"))?;
        write_json(&self.path, definitions)
    }
}
