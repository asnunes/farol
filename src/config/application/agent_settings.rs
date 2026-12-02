use crate::agent::domain::{AgentTarget, Provider, ProviderRuntime};
use crate::config::domain::agents::{AgentAction, AgentPreferences, Catalog};
use crate::error::{Error, Result};
use std::sync::Arc;

#[derive(Clone)]
pub struct AgentSettings {
    pub(super) store: Arc<dyn AgentPreferences>,
    pub(super) runtime: Arc<dyn ProviderRuntime>,
    pub(super) actions: &'static [AgentAction],
}

impl AgentSettings {
    pub fn new(
        store: Arc<dyn AgentPreferences>,
        runtime: Arc<dyn ProviderRuntime>,
        actions: &'static [AgentAction],
    ) -> Self {
        Self {
            store,
            runtime,
            actions,
        }
    }

    pub fn independent_recipients(&self) -> Result<Vec<crate::agent::domain::RecipientOption>> {
        use crate::agent::domain::{Recipient, RecipientOption};
        self.store
            .providers()?
            .into_iter()
            .filter(|(_, p)| self.runtime.available(p))
            .map(|(id, p)| {
                let catalog = self.store.catalog(&id, &p)?;
                let default = catalog.models.iter().find(|m| m.provider_default);
                Ok(RecipientOption {
                    model: default.and_then(|m| m.resolved_label.clone()),
                    effort: default.and_then(|m| m.default_effort.clone()),
                    harness: p.harness.name().into(),
                    default_for: vec![],
                    recipient: Recipient::Independent { provider: id },
                    label: p.label,
                })
            })
            .collect()
    }
    pub fn actions(&self) -> &[AgentAction] {
        self.actions
    }
    pub fn refresh(&self, id: &str) -> Result<()> {
        let p = self.provider(id)?;
        let catalog = match self.runtime.inspect(&p) {
            Ok(models) => Catalog {
                models,
                diagnostic: None,
            },
            Err(error) => Catalog {
                models: vec![],
                diagnostic: Some(error.to_string()),
            },
        };
        self.store.save_catalog(id, &p, &catalog)
    }
    pub fn target(&self, action: &AgentAction) -> Result<AgentTarget> {
        self.store.target(action)
    }
    pub fn resolve_target(&self, target: &AgentTarget) -> Result<Option<Provider>> {
        let AgentTarget::Independent { provider, options } = target else {
            return Ok(None);
        };
        let p = self.provider(provider)?;
        if !self.runtime.available(&p) {
            return Err(Error::msg(format!(
                "{} is unavailable. Check its executable in Agents settings.",
                p.label
            )));
        }
        if options.model.as_ref().is_some_and(|m| {
            m.trim().is_empty()
                || m.trim() != m
                || m.starts_with('-')
                || m.contains(char::is_control)
        }) {
            return Err(Error::msg("Enter a valid model ID."));
        }
        if options.manual && options.model.is_none() {
            return Err(Error::msg("Enter a manual model ID."));
        }
        if options.model.is_some() || options.effort.is_some() {
            let catalog = self.store.catalog(provider, &p)?;
            let known = catalog.models.iter().find(|m| match &options.model {
                Some(id) => m.id == *id,
                None => m.provider_default,
            });
            if let Some(model) = &options.model
                && !options.manual
                && known.is_none()
            {
                return Err(Error::msg(format!(
                    "Model {model} is no longer listed. Refresh the catalog or enter a manual model ID."
                )));
            }
            if let Some(effort) = &options.effort
                && !known.is_some_and(|m| m.efforts.contains(effort))
            {
                let model = options.model.as_deref().unwrap_or("the default model");
                return Err(Error::msg(format!(
                    "Effort {effort} is not available for {model}."
                )));
            }
        }
        Ok(Some(p))
    }
    fn provider(&self, id: &str) -> Result<Provider> {
        self.store.providers()?.remove(id).ok_or_else(|| {
            Error::msg(format!(
                "Unknown agent provider {id}. Check Agents settings."
            ))
        })
    }
    pub fn runtime(&self) -> Arc<dyn ProviderRuntime> {
        self.runtime.clone()
    }
}
