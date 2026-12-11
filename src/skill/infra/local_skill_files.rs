use crate::error::{Error, Result};
use crate::shared::paths::write_json;
use crate::skill::domain::{SkillFiles, SkillInstallation};
use std::path::{Path, PathBuf};

pub struct LocalSkillFiles {
    directory: PathBuf,
}

impl LocalSkillFiles {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }
    fn installations(&self) -> Result<Vec<SkillInstallation>> {
        match std::fs::read(self.directory.join("skill-installations.json")) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(e.into()),
        }
    }
}

impl SkillFiles for LocalSkillFiles {
    fn roots(&self) -> Result<Vec<PathBuf>> {
        Ok(self.installations()?.into_iter().map(|i| i.root).collect())
    }
    fn register(&self, root: &Path, document: &str) -> Result<()> {
        let root = std::fs::canonicalize(root)?;
        let mut installations = self.installations()?;
        installations.retain(|i| i.root != root);
        installations.push(SkillInstallation {
            root,
            version: env!("CARGO_PKG_VERSION").into(),
            revision: crate::lenses::domain::stable_hash(document),
        });
        std::fs::create_dir_all(&self.directory)?;
        write_json(
            &self.directory.join("skill-installations.json"),
            &installations,
        )
    }
    fn outdated(&self, document: &str) -> Result<Vec<PathBuf>> {
        Ok(self
            .installations()?
            .into_iter()
            .filter(|i| {
                i.version != env!("CARGO_PKG_VERSION")
                    || i.revision != crate::lenses::domain::stable_hash(document)
                    || std::fs::read_to_string(i.root.join("farol/SKILL.md"))
                        .ok()
                        .as_deref()
                        != Some(document)
            })
            .map(|i| i.root)
            .collect())
    }
    fn write(&self, root: &Path, path: &str, text: &str, executable: bool) -> Result<()> {
        let result = || -> std::io::Result<()> {
            std::fs::create_dir_all(root)?;
            let mut parent = root.to_path_buf();
            let relative = Path::new(path);
            for component in relative.parent().unwrap().components() {
                parent.push(component);
                if std::fs::symlink_metadata(&parent).is_ok_and(|m| m.file_type().is_symlink()) {
                    std::fs::remove_file(&parent)?;
                }
                std::fs::create_dir_all(&parent)?;
            }
            let target = root.join(relative);
            if std::fs::symlink_metadata(&target).is_ok_and(|m| m.file_type().is_symlink()) {
                std::fs::remove_file(&target)?;
            }
            std::fs::write(&target, text)?;
            #[cfg(unix)]
            if executable {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755))?;
            }
            Ok(())
        };
        result().map_err(|source| Error::CannotWrite {
            path: root.join(path).display().to_string(),
            source,
        })
    }
}
