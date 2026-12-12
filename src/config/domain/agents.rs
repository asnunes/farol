use super::ConfigError;
use crate::agent::domain::{
    AgentDomain, Model, ModelOptions, Provider, ProviderId, Recipient, RecipientOption,
};
use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct DomainSettings {
    pub preferred: Option<ProviderId>,
    pub providers: BTreeMap<ProviderId, ModelOptions>,
}
impl DomainSettings {
    pub fn choices(
        &self,
        domain: AgentDomain,
        providers: &[ProviderConfiguration],
    ) -> Vec<RecipientOption> {
        let mut choices: Vec<_> = providers
            .iter()
            .filter_map(|entry| entry.choice(domain, self.options(&entry.id)))
            .collect();
        if let Some(preferred) = &self.preferred {
            choices.sort_by_key(|option| match &option.recipient {
                Recipient::Independent { provider } => provider != preferred,
                Recipient::Origin {} => false,
            });
        }
        choices
    }

    pub fn options(&self, provider: &ProviderId) -> ModelOptions {
        self.providers.get(provider).cloned().unwrap_or_default()
    }
}

pub trait AgentPreferences: Send + Sync {
    fn providers(&self) -> Result<BTreeMap<ProviderId, Provider>>;
    fn domain(&self, domain: AgentDomain) -> Result<DomainSettings>;
    fn save(&self, domain: AgentDomain, settings: &DomainSettings) -> Result<()>;
    fn set_executable(&self, id: &ProviderId, provider: Provider) -> Result<()>;
    fn catalog(&self, id: &ProviderId, p: &Provider) -> Result<Catalog>;
    fn save_catalog(&self, id: &ProviderId, p: &Provider, catalog: &Catalog) -> Result<()>;
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Catalog {
    pub models: Vec<Model>,
    pub diagnostic: Option<String>,
}

impl Catalog {
    pub fn validate_selection(&self, options: &ModelOptions) -> Result<()> {
        let selected = self.selected_model(options.model());
        if let Some(id) = options.model() {
            let requires_listing = !options.manual();
            if requires_listing && selected.is_none() {
                return Err(ConfigError::ModelNotListed(id.into()).into());
            }
        }

        if let Some(effort) = options.effort() {
            let supports_effort =
                selected.is_some_and(|model| model.efforts.iter().any(|level| level == effort));
            if !supports_effort {
                let name = options.model().unwrap_or("the default model");
                return Err(ConfigError::UnsupportedEffort {
                    effort: effort.into(),
                    model: name.to_owned(),
                }
                .into());
            }
        }
        Ok(())
    }

    pub fn selected_model(&self, id: Option<&str>) -> Option<&Model> {
        match id {
            Some(id) => self.models.iter().find(|model| model.id == id),
            None => self.models.iter().find(|model| model.provider_default),
        }
    }
}

pub struct AgentConfiguration {
    pub providers: Vec<ProviderConfiguration>,
    pub domains: Vec<(AgentDomain, DomainSettings)>,
}

pub struct ProviderConfiguration {
    pub id: ProviderId,
    pub provider: Provider,
    pub available: bool,
    pub catalog: Catalog,
}

impl ProviderConfiguration {
    fn choice(&self, domain: AgentDomain, options: ModelOptions) -> Option<RecipientOption> {
        if !self.available || self.catalog.validate_selection(&options).is_err() {
            return None;
        }
        let model = self.catalog.selected_model(options.model());
        let label = match options.model() {
            Some(id) => Some(model.map(|m| m.label.as_str()).unwrap_or(id).to_owned()),
            None => model.and_then(|m| m.resolved_label.clone()),
        };
        let effort = options
            .effort()
            .map(str::to_owned)
            .or_else(|| model.and_then(|m| m.default_effort.clone()));
        Some(RecipientOption {
            domain,
            harness: self.provider.harness.name().into(),
            label: self.provider.label.clone(),
            recipient: Recipient::Independent {
                provider: self.id.clone(),
            },
            model: label,
            effort,
        })
    }
}
