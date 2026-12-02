use crate::agent::domain::{AgentTarget, Model, Provider};
use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub struct AgentAction {
    pub id: &'static str,
    pub label: &'static str,
}

pub trait AgentPreferences: Send + Sync {
    fn providers(&self) -> Result<BTreeMap<String, Provider>>;
    fn target(&self, action: &AgentAction) -> Result<AgentTarget>;
    fn save(&self, action: &AgentAction, target: &AgentTarget) -> Result<()>;
    fn catalog(&self, id: &str, p: &Provider) -> Result<Catalog>;
    fn save_catalog(&self, id: &str, p: &Provider, catalog: &Catalog) -> Result<()>;
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Catalog {
    pub models: Vec<Model>,
    pub diagnostic: Option<String>,
}
