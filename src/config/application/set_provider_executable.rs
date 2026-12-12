use super::{AgentsView, GetAgentSettings};
use crate::error::{Error, Result};
use std::path::PathBuf;

#[derive(Clone)]
pub struct SetProviderExecutable(pub GetAgentSettings);

impl SetProviderExecutable {
    pub fn execute(&self, id: &str, path: Option<String>) -> Result<AgentsView> {
        let settings = &self.0.settings;
        let mut provider = settings.provider(id)?;
        provider.executable = path.map(PathBuf::from);
        if !settings.runtime(&provider).cli_available(&provider) && provider.executable.is_some() {
            return Err(Error::msg(
                "Executable unavailable. Enter an executable path or leave it blank for the default.",
            ));
        }
        settings.store.set_executable(id, provider)?;
        self.0.execute()
    }
}
