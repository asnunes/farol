use crate::agent::domain::{AgentTarget, Provider, ProviderRuntime, ProviderRuntimes};
use crate::config::domain::agents::{AgentAction, AgentPreferences, Catalog};
use crate::error::{Error, Result};
use std::sync::Arc;

#[derive(Clone)]
pub struct AgentSettings {
    pub(super) store: Arc<dyn AgentPreferences>,
    runtimes: ProviderRuntimes,
    pub(super) actions: &'static [AgentAction],
}

impl AgentSettings {
    pub fn new(
        store: Arc<dyn AgentPreferences>,
        runtimes: ProviderRuntimes,
        actions: &'static [AgentAction],
    ) -> Self {
        Self {
            store,
            runtimes,
            actions,
        }
    }

    pub fn available_providers(&self) -> Result<Vec<(String, Provider, Catalog)>> {
        self.store
            .providers()?
            .into_iter()
            .filter(|(_, provider)| self.runtime(provider).cli_available(provider))
            .map(|(id, provider)| {
                let catalog = self.store.catalog(&id, &provider)?;
                Ok((id, provider, catalog))
            })
            .collect()
    }

    pub fn actions(&self) -> &[AgentAction] {
        self.actions
    }
    pub fn refresh(&self, id: &str) -> Result<()> {
        let p = self.provider(id)?;
        let catalog = match self.runtime(&p).discover_models(&p) {
            Ok(models) if models.is_empty() => Catalog {
                models,
                diagnostic: Some(
                    "The CLI did not report a model catalog. Use its default or enter a model ID."
                        .into(),
                ),
            },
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
        let AgentTarget::Independent {
            provider: provider_id,
            options,
        } = target
        else {
            return Ok(None);
        };
        let provider = self.available_provider(provider_id)?;
        options.validate_model_id()?;
        if options.requires_catalog() {
            self.store
                .catalog(provider_id, &provider)?
                .validate_selection(options)?;
        }
        Ok(Some(provider))
    }

    fn available_provider(&self, id: &str) -> Result<Provider> {
        let provider = self.provider(id)?;
        if self.runtime(&provider).cli_available(&provider) {
            return Ok(provider);
        }
        Err(Error::msg(format!(
            "{} is unavailable. Check its executable in Agents settings.",
            provider.label
        )))
    }

    fn provider(&self, id: &str) -> Result<Provider> {
        self.store.providers()?.remove(id).ok_or_else(|| {
            Error::msg(format!(
                "Unknown agent provider {id}. Check Agents settings."
            ))
        })
    }
    pub fn runtime(&self, provider: &Provider) -> &Arc<dyn ProviderRuntime> {
        self.runtimes.for_harness(&provider.harness)
    }
}
