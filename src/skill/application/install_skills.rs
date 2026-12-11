use super::SkillDocument;
use crate::error::Result;
use crate::lenses::domain::EffectiveCatalog;
use crate::skill::domain::SkillFiles;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone)]
pub struct InstallSkills {
    files: Arc<dyn SkillFiles>,
}

impl InstallSkills {
    pub fn new(files: Arc<dyn SkillFiles>) -> Self {
        Self { files }
    }

    pub fn execute(&self, root: &Path, catalog: &EffectiveCatalog) -> Result<()> {
        let document = SkillDocument(catalog).to_string();
        self.files.write(root, "farol/SKILL.md", &document, false)?;
        for (path, text, executable) in COMPANIONS {
            self.files.write(root, path, text, *executable)?;
        }
        self.files.register(root, &document)
    }
}

const COMPANIONS: &[(&str, &str, bool)] = &[
    (
        "farol-maintain-map/SKILL.md",
        include_str!("../../../skills/farol-maintain-map/SKILL.md"),
        false,
    ),
    (
        "farol-map-from-review/SKILL.md",
        include_str!("../../../skills/farol-map-from-review/SKILL.md"),
        false,
    ),
    (
        "farol-import-map/SKILL.md",
        include_str!("../../../skills/farol-import-map/SKILL.md"),
        false,
    ),
    (
        "farol-share-map/SKILL.md",
        include_str!("../../../skills/farol-share-map/SKILL.md"),
        false,
    ),
    (
        "farol-publish-review/SKILL.md",
        include_str!("../../../skills/farol-publish-review/SKILL.md"),
        false,
    ),
    (
        "farol-pr-context/SKILL.md",
        include_str!("../../../skills/farol-pr-context/SKILL.md"),
        false,
    ),
    (
        "farol-pr-context/scripts/ensure_pr_checkout.sh",
        include_str!("../../../skills/farol-pr-context/scripts/ensure_pr_checkout.sh"),
        true,
    ),
];
