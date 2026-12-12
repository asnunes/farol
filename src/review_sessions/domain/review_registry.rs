use super::ReviewInfo;
use crate::agent::domain::AgentAddress;
use crate::diff::domain::ScopeRequest;
use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub trait ReviewRegistry: Send + Sync {
    fn servers(&self) -> Result<Vec<Box<dyn ReviewHost>>>;
    fn primary(&self) -> Result<Option<Box<dyn ReviewHost>>> {
        Ok(self.servers()?.into_iter().next())
    }
}

pub trait ReviewHost: Send + Sync {
    fn port(&self) -> u16;
    fn reviews(&self) -> Result<Vec<ReviewInfo>>;
    fn connect_agent(&self, id: &str, agent: &AgentAddress) -> Result<()>;
    fn close_review(&self, id: &str) -> Result<()>;
    fn open_review(&self, request: &OpenRequest) -> Result<ReviewInfo>;
}

pub trait ReviewLauncher: Send + Sync {
    fn show(&self, port: u16, review: &ReviewInfo);
    fn detached(&self) -> Result<Box<dyn ReviewHost>>;
    fn foreground(&self, request: OpenRequest, port: Option<u16>, browser: bool) -> Result<()>;
}

#[derive(Clone, Serialize, Deserialize)]
pub struct OpenRequest {
    pub root: PathBuf,
    pub name: Option<String>,
    pub mode: Option<crate::comments::domain::ReviewMode>,
    pub config: SessionConfig,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SessionConfig {
    #[serde(flatten)]
    pub scope: ScopeRequest,
    pub watch: bool,
    /// The session the review reports to, from the invocation that knew one.
    #[serde(default)]
    pub agent: Option<AgentAddress>,
}

impl SessionConfig {
    /// Reopening in a plain shell cannot replace the session that knows the branch.
    pub fn inherit_agent(&mut self, previous: &Self) {
        if self.agent.is_none() {
            self.agent.clone_from(&previous.agent);
        }
    }
}

/// The live catalog owns session lifetimes. A closed review cannot be relinked.
pub trait SessionLinks: Send + Sync {
    fn replace_agent(&self, id: &str, agent: AgentAddress) -> bool;
}
