use crate::agent::domain::{AgentTarget, Harness, Provider};
use crate::config::domain::agents::{AgentAction, AgentPreferences, Catalog};
use crate::error::{Error, Result};
use serde::{Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub struct FileAgentPreferences {
    dir: PathBuf,
}
impl FileAgentPreferences {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir: dir.join("agents"),
        }
    }
    fn file(&self, section: &str, id: &str) -> PathBuf {
        self.dir.join(section).join(format!("{id}.json"))
    }
}

impl AgentPreferences for FileAgentPreferences {
    fn providers(&self) -> Result<BTreeMap<String, Provider>> {
        let mut providers = BTreeMap::new();
        for (id, harness) in [("claude", Harness::ClaudeCode), ("codex", Harness::Codex)] {
            providers.insert(
                id.into(),
                Provider {
                    label: harness.name().into(),
                    harness,
                    executable: None,
                    env: BTreeMap::new(),
                },
            );
        }
        let custom: BTreeMap<String, Provider> =
            read(&self.dir.join("providers.json"))?.unwrap_or_default();
        for (id, provider) in custom {
            if id.is_empty()
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                || provider.label.trim().is_empty()
                || provider.label.contains(char::is_control)
            {
                return Err(Error::msg(
                    "Invalid provider in agents/providers.json. Use a lowercase ID and a label.",
                ));
            }
            providers.insert(id, provider);
        }
        Ok(providers)
    }
    fn target(&self, action: &AgentAction) -> Result<AgentTarget> {
        Ok(read(&self.file("actions", action.id))?.unwrap_or_default())
    }
    fn save(&self, action: &AgentAction, target: &AgentTarget) -> Result<()> {
        write(&self.file("actions", action.id), target)
    }
    fn catalog(&self, id: &str, p: &Provider) -> Result<Catalog> {
        let stored: Option<(u64, Catalog)> = read(&self.file("catalogs", id))?;
        Ok(stored
            .filter(|(k, _)| *k == fingerprint(p))
            .map(|(_, v)| v)
            .unwrap_or_default())
    }
    fn save_catalog(&self, id: &str, p: &Provider, catalog: &Catalog) -> Result<()> {
        write(&self.file("catalogs", id), &(fingerprint(p), catalog))
    }
}

fn fingerprint(provider: &Provider) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut hash = DefaultHasher::new();
    hash.write(&serde_json::to_vec(provider).expect("provider serializes"));
    hash.finish()
}
fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match std::fs::read(path) {
        Ok(raw) => serde_json::from_slice(&raw)
            .map(Some)
            .map_err(|e| Error::msg(format!("Invalid {}: {e}", path.display()))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn write(path: &Path, value: &impl Serialize) -> Result<()> {
    let dir = path.parent().expect("settings file has a directory");
    std::fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&serde_json::to_vec_pretty(value)?)?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}
