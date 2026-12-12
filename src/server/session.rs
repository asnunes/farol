use std::sync::Arc;

use super::SessionConfig;
use tokio::sync::watch;

use crate::agent::domain::AgentAddress;

use crate::error::Result;
use crate::server::{ServerUseCaseFactory, ServerUseCases};

#[derive(Clone)]
pub(super) struct ReviewScopeInfo {
    pub root: std::path::PathBuf,
    pub branch: String,
    pub base: String,
}

/// Configuration survives requests; resolved Git windows do not.
pub(super) struct Session {
    factory: Arc<dyn ServerUseCaseFactory>,
    config: watch::Sender<SessionConfig>,
    identity: watch::Sender<ReviewScopeInfo>,
}

impl Session {
    pub fn new(
        factory: Arc<dyn ServerUseCaseFactory>,
        config: SessionConfig,
        identity: ReviewScopeInfo,
    ) -> Self {
        Self {
            factory,
            config: watch::channel(config).0,
            identity: watch::channel(identity).0,
        }
    }

    pub fn open(&self) -> Result<ServerUseCases> {
        let config = self.config.borrow().clone();
        let cases = self.factory.build(config.scope, config.agent)?;
        self.record(&cases)?;
        Ok(cases)
    }

    pub fn configure(&self, mut config: SessionConfig, identity: ReviewScopeInfo) {
        config.inherit_agent(&self.config.borrow());
        self.identity.send_replace(identity);
        self.config.send_replace(config);
    }

    pub fn connect(&self, agent: AgentAddress) {
        self.config.send_modify(|config| config.agent = Some(agent));
    }

    pub fn identity(&self) -> ReviewScopeInfo {
        self.identity.borrow().clone()
    }

    pub fn changes(&self) -> watch::Receiver<SessionConfig> {
        self.config.subscribe()
    }

    fn record(&self, cases: &ServerUseCases) -> Result<()> {
        let scope = cases.reading.scope.execute()?;
        let mut entry = self.identity();
        if entry.branch == scope.branch && entry.base == scope.base_ref {
            return Ok(());
        }
        entry.branch = scope.branch;
        entry.base = scope.base_ref;
        self.identity.send_replace(entry);
        Ok(())
    }
}
