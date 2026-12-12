use crate::agent::domain::{
    AgentDomain, AgentError, ModelOptions, Provider, ProviderDirectory, ProviderId,
    ProviderRuntime, ProviderRuntimes, RecipientOption, SelectedProvider,
};
use crate::config::domain::ConfigError;
use crate::config::domain::agents::{
    AgentConfiguration, AgentPreferences, Catalog, ProviderConfiguration,
};
use crate::error::Result;
use std::sync::Arc;

#[derive(Clone)]
pub struct AgentSettings {
    pub(super) store: Arc<dyn AgentPreferences>,
    runtimes: ProviderRuntimes,
}

impl AgentSettings {
    pub fn new(store: Arc<dyn AgentPreferences>, runtimes: ProviderRuntimes) -> Self {
        Self { store, runtimes }
    }

    pub(super) fn snapshot(&self) -> Result<AgentConfiguration> {
        let providers = self.providers(true)?;
        let domains = AgentDomain::ALL
            .into_iter()
            .map(|id| Ok((id, self.store.domain(id)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(AgentConfiguration { providers, domains })
    }

    // Opening Settings can discover new models. Reading comments must not launch a CLI.
    fn providers(&self, discover: bool) -> Result<Vec<ProviderConfiguration>> {
        self.store
            .providers()?
            .into_iter()
            .map(|(id, provider)| {
                let available = self.runtime(&provider).cli_available(&provider);
                let mut catalog = self.store.catalog(&id, &provider)?;
                if discover
                    && available
                    && catalog.models.is_empty()
                    && catalog.diagnostic.is_none()
                {
                    self.refresh(&id)?;
                    catalog = self.store.catalog(&id, &provider)?;
                }
                Ok(ProviderConfiguration {
                    id,
                    provider,
                    available,
                    catalog,
                })
            })
            .collect()
    }

    pub(super) fn refresh(&self, id: &ProviderId) -> Result<()> {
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
    pub(super) fn validate(&self, id: &ProviderId, options: &ModelOptions) -> Result<Provider> {
        let provider = self.provider(id)?;
        if !self.runtime(&provider).cli_available(&provider) {
            return Err(ConfigError::ProviderUnavailable(provider.label).into());
        }
        self.store
            .catalog(id, &provider)?
            .validate_selection(options)?;
        Ok(provider)
    }

    pub(super) fn provider(&self, id: &ProviderId) -> Result<Provider> {
        self.store
            .providers()?
            .remove(id)
            .ok_or_else(|| ConfigError::UnknownProvider(id.as_str().into()).into())
    }
    pub(super) fn runtime(&self, provider: &Provider) -> &Arc<dyn ProviderRuntime> {
        self.runtimes.for_harness(&provider.harness)
    }
}

impl ProviderDirectory for AgentSettings {
    fn choices(&self) -> Result<Vec<RecipientOption>> {
        let providers = self.providers(false)?;
        let mut options = Vec::new();
        for domain in AgentDomain::ALL {
            if let Ok(settings) = self.store.domain(domain) {
                options.extend(settings.choices(domain, &providers));
            }
        }
        Ok(options)
    }

    fn select(&self, domain: AgentDomain, id: &ProviderId) -> Result<SelectedProvider> {
        let selected = self.restore(id, self.store.domain(domain)?.options(id))?;
        if !self
            .runtime(&selected.provider)
            .login(&selected.provider)
            .allows_requests()
        {
            return Err(AgentError::SignIn(selected.provider.label).into());
        }
        Ok(selected)
    }

    fn restore(&self, id: &ProviderId, options: ModelOptions) -> Result<SelectedProvider> {
        let provider = self.validate(id, &options)?;
        Ok(SelectedProvider {
            id: id.clone(),
            runtime: self.runtime(&provider).clone(),
            provider,
            options,
        })
    }
}
