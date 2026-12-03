use crate::agent::domain::{AgentTarget, Model, ModelOptions, Provider};
use crate::error::{Error, Result};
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

impl Catalog {
    pub fn validate_selection(&self, options: &ModelOptions) -> Result<()> {
        let selected = self.selected_model(options.model.as_deref());
        if let Some(id) = &options.model {
            let requires_listing = !options.manual;
            if requires_listing && selected.is_none() {
                return Err(Error::msg(format!(
                    "Model {id} is no longer listed. Refresh the catalog or enter a manual model ID."
                )));
            }
        }

        if let Some(effort) = &options.effort {
            let supports_effort = selected.is_some_and(|model| model.efforts.contains(effort));
            if !supports_effort {
                let name = options.model.as_deref().unwrap_or("the default model");
                return Err(Error::msg(format!(
                    "Effort {effort} is not available for {name}."
                )));
            }
        }
        Ok(())
    }

    fn selected_model(&self, id: Option<&str>) -> Option<&Model> {
        match id {
            Some(id) => self.models.iter().find(|model| model.id == id),
            None => self.models.iter().find(|model| model.provider_default),
        }
    }
}
