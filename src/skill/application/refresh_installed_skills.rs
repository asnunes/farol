use super::InstallSkills;
use crate::error::{Error, Result};
use crate::lenses::domain::EffectiveCatalog;
use crate::skill::domain::SkillFiles;
use std::sync::Arc;

#[derive(Clone)]
pub struct RefreshInstalledSkills {
    files: Arc<dyn SkillFiles>,
    install: InstallSkills,
}

impl RefreshInstalledSkills {
    pub fn new(files: Arc<dyn SkillFiles>, install: InstallSkills) -> Self {
        Self { files, install }
    }
    pub fn execute(&self, catalog: &EffectiveCatalog) -> Result<()> {
        let mut failures = Vec::new();
        for root in self.files.roots()? {
            if let Err(error) = self.install.execute(&root, catalog) {
                failures.push(format!(
                    "{}: {error}. Run farol skill install --dir '{}'",
                    root.display(),
                    root.display()
                ));
            }
        }
        if !failures.is_empty() {
            return Err(Error::msg(failures.join("\n")));
        }
        Ok(())
    }
}
