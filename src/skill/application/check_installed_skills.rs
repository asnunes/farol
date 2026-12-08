use super::SkillDocument;
use crate::error::Result;
use crate::lenses::domain::EffectiveCatalog;
use crate::skill::domain::SkillFiles;
use std::path::PathBuf;
use std::sync::Arc;

pub struct CheckInstalledSkills(pub Arc<dyn SkillFiles>);

impl CheckInstalledSkills {
    pub fn execute(&self, catalog: &EffectiveCatalog) -> Result<Vec<PathBuf>> {
        self.0.outdated(&SkillDocument(catalog).to_string())
    }
}
