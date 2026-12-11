use crate::error::Result;
use std::path::{Path, PathBuf};

pub trait SkillFiles: Send + Sync {
    fn roots(&self) -> Result<Vec<PathBuf>>;
    fn register(&self, root: &Path, document: &str) -> Result<()>;
    fn outdated(&self, document: &str) -> Result<Vec<PathBuf>>;
    fn write(&self, root: &Path, path: &str, text: &str, executable: bool) -> Result<()>;
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct SkillInstallation {
    pub root: PathBuf,
    pub version: String,
    pub revision: String,
}
