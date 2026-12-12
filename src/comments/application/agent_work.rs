use super::{Admission, SubjectKey, Ticket};
use crate::agent::domain::{
    AgentChannel, AgentDomain, AgentError, AgentTarget, CapturedReply, Login, ModelOptions,
    Provider, ProviderRuntime, Recipient, RecipientOption, ReplyVia,
};
use crate::config::application::AgentSettings;
use crate::error::{Error, Result};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
pub struct AgentWork {
    settings: AgentSettings,
    admission: Admission,
    root: PathBuf,
    review: PathBuf,
    origin: Option<(String, Arc<dyn AgentChannel>)>,
}

impl AgentWork {
    pub fn new(
        settings: AgentSettings,
        admission: Admission,
        root: PathBuf,
        review: PathBuf,
        origin: Option<(String, Arc<dyn AgentChannel>)>,
    ) -> Self {
        Self {
            settings,
            admission,
            root,
            review,
            origin,
        }
    }

    pub fn origin(&self) -> Option<&str> {
        self.origin
            .as_ref()
            .filter(|(_, channel)| channel.has_route())
            .map(|(_, channel)| channel.harness())
    }

    /// Preserve provider order within a domain so filtering signed-out entries
    /// in the browser and choosing a default on the server agree.
    pub fn recipients(&self) -> Vec<RecipientOption> {
        let mut options = Vec::new();
        if let Some(harness) = self.origin() {
            options.push(RecipientOption {
                domain: AgentDomain::Ask,
                harness: harness.into(),
                model: None,
                effort: None,
                recipient: Recipient::Origin {},
                label: "Original session".into(),
            });
        }
        let Ok(providers) = self.settings.available_providers() else {
            return options;
        };
        for domain in AgentDomain::ALL {
            let Ok(settings) = self.settings.domain(domain) else {
                continue;
            };
            let mut choices = Vec::new();
            for (id, provider, catalog) in &providers {
                let selection = settings.options(id);
                if selection.requires_catalog() && catalog.validate_selection(&selection).is_err() {
                    continue;
                }
                let model = catalog.selected_model(selection.model.as_deref());
                let label = match selection.model {
                    Some(id) => Some(model.map(|m| m.label.clone()).unwrap_or(id)),
                    None => model.and_then(|m| m.resolved_label.clone()),
                };
                let effort = selection
                    .effort
                    .or_else(|| model.and_then(|m| m.default_effort.clone()));
                let option = RecipientOption {
                    domain,
                    harness: provider.harness.name().into(),
                    label: provider.label.clone(),
                    recipient: Recipient::Independent {
                        provider: id.clone(),
                    },
                    model: label,
                    effort,
                };
                if settings.preferred.as_ref() == Some(id) {
                    choices.insert(0, option)
                } else {
                    choices.push(option)
                }
            }
            options.extend(choices);
        }
        options
    }

    pub fn resolve_for_send(
        &self,
        domain: AgentDomain,
        recipient: Option<Recipient>,
    ) -> Result<Destination> {
        if matches!(recipient, Some(Recipient::Origin {})) {
            if domain != AgentDomain::Ask {
                return Err(Error::msg(
                    "Only Ask can use the original session. Choose an independent provider.",
                ));
            }
            return self.from_target(AgentTarget::Origin {});
        }
        if let Some(Recipient::Independent { provider }) = recipient {
            return self.independent(domain, provider);
        }
        if domain == AgentDomain::Ask && self.origin().is_some() {
            return self.from_target(AgentTarget::Origin {});
        }
        for option in self.recipients().into_iter().filter(|o| o.domain == domain) {
            if let Recipient::Independent { provider } = option.recipient
                && let Ok(dest) = self.independent(domain, provider)
            {
                return Ok(dest);
            }
        }
        if domain == AgentDomain::Ask {
            return self.from_target(AgentTarget::Origin {});
        }
        Err(Error::msg(
            "No signed-in provider available. Configure one in Settings → Agents.",
        ))
    }

    fn independent(&self, domain: AgentDomain, id: String) -> Result<Destination> {
        let options = self.settings.domain(domain)?.options(&id);
        let destination = self.from_target(AgentTarget::Independent {
            provider: id,
            options,
        })?;
        if let Destination::Independent {
            runtime, provider, ..
        } = &destination
            && runtime.login(provider) != Login::SignedIn
        {
            return Err(Error::msg(format!(
                "Check sign-in for {} in Settings → Agents.",
                provider.label
            )));
        }
        Ok(destination)
    }

    pub fn from_target(&self, target: AgentTarget) -> Result<Destination> {
        match &target {
            AgentTarget::Origin {} => {
                let (key, channel) = self.origin.as_ref().ok_or(AgentError::NoSession)?;
                Ok(Destination::Origin {
                    key: key.clone(),
                    channel: channel.clone(),
                })
            }
            AgentTarget::Independent {
                options,
                provider: id,
            } => {
                let provider = self
                    .settings
                    .resolve_target(&target)?
                    .ok_or_else(|| Error::msg("Independent provider required."))?;
                Ok(Destination::Independent {
                    runtime: self.settings.runtime(&provider).clone(),
                    options: options.clone(),
                    provider,
                    root: self.root.clone(),
                    provider_id: id.clone(),
                })
            }
        }
    }

    pub fn observe_existing(
        &self,
        id: &str,
        w: &crate::comments::domain::Waiting,
        comments: super::Comments,
    ) {
        let key = w.origin_key.clone().or_else(|| {
            if matches!(w.target, AgentTarget::Origin { .. }) {
                self.origin.as_ref().map(|(k, _)| k.clone())
            } else {
                None
            }
        });
        let id = id.to_owned();
        self.admission.observe(
            SubjectKey(self.review.clone(), Some(id.clone())),
            key,
            move || !comments.still_waiting(&id),
        );
    }

    pub fn reserve(&self, id: Option<&str>, dest: &Destination) -> Result<Ticket> {
        self.admission.reserve(
            SubjectKey(self.review.clone(), id.map(str::to_owned)),
            dest.origin_key().map(str::to_owned),
        )
    }
}
pub enum Destination {
    Origin {
        key: String,
        channel: Arc<dyn AgentChannel>,
    },
    Independent {
        runtime: Arc<dyn ProviderRuntime>,
        provider: Provider,
        options: ModelOptions,
        root: PathBuf,
        provider_id: String,
    },
}
impl Destination {
    pub fn name(&self) -> &str {
        match self {
            Self::Origin { channel, .. } => channel.harness(),
            Self::Independent { provider, .. } => &provider.label,
        }
    }
    pub fn target(&self) -> AgentTarget {
        match self {
            Self::Origin { .. } => AgentTarget::Origin {},
            Self::Independent {
                provider_id,
                options,
                ..
            } => AgentTarget::Independent {
                provider: provider_id.clone(),
                options: options.clone(),
            },
        }
    }
    pub fn origin_key(&self) -> Option<&str> {
        match self {
            Self::Origin { key, .. } => Some(key),
            _ => None,
        }
    }

    pub fn request(self, make: impl FnOnce(ReplyVia) -> String) -> Result<Option<CapturedReply>> {
        match self {
            Self::Origin { channel, .. } => Ok(channel.request(make)?),
            Self::Independent {
                runtime,
                provider,
                options,
                root,
                ..
            } => {
                let text = make(ReplyVia::Chat);
                Ok(Some(CapturedReply::direct(move || {
                    runtime
                        .run(&provider, &options, &root, &text)
                        .map_err(std::io::Error::other)
                })))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::domain::ReplyVia;
    use crate::config::domain::agents::DomainSettings;

    #[test]
    fn queued_work_uses_the_model_and_effort_from_acceptance() {
        let dir = tempfile::tempdir().unwrap();
        let executable = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/direct-provider.sh");
        let path = dir.path().join("agents");
        std::fs::create_dir(&path).unwrap();
        let providers = serde_json::json!({
            "local": {
                "harness":"claude-code",
                "label":"Local",
                "executable": executable,
                "env":{"FAROL_TEST_RETURN_ARGS":"1","FAROL_TEST_ACCOUNT":"fixture"}
            }
        });
        std::fs::write(path.join("providers.json"), providers.to_string()).unwrap();
        let jobs = crate::cmd::test_agent_work(None, dir.path(), Admission::default());
        let settings = &jobs.settings;
        let provider = settings
            .resolve_target(&AgentTarget::Independent {
                provider: "local".into(),
                options: ModelOptions::default(),
            })
            .unwrap()
            .unwrap();
        let store = crate::config::infra::FileAgentPreferences::new(dir.path().into());
        use crate::config::domain::agents::{AgentPreferences, Catalog};
        store
            .save_catalog(
                "local",
                &provider,
                &Catalog {
                    models: ["first", "next"]
                        .into_iter()
                        .map(|id| crate::agent::domain::Model {
                            resolved_label: None,
                            default_effort: None,
                            provider_default: false,
                            id: id.into(),
                            label: id.into(),
                            efforts: vec!["low".into(), "high".into()],
                        })
                        .collect(),
                    diagnostic: None,
                },
            )
            .unwrap();
        let choice = |model: &str, effort: &str| DomainSettings {
            preferred: Some("local".into()),
            providers: [(
                "local".into(),
                ModelOptions {
                    model: Some(model.into()),
                    effort: Some(effort.into()),
                    manual: false,
                },
            )]
            .into(),
        };
        let action = AgentDomain::PullRequest;
        store.save(action, &choice("first", "high")).unwrap();
        let dest = jobs.resolve_for_send(action, None).unwrap();
        let held = jobs.reserve(None, &dest).unwrap().start().unwrap();
        let queued = jobs.reserve(None, &dest).unwrap();
        assert!(queued.queued, "the first draft occupies the same subject");
        store.save(action, &choice("next", "low")).unwrap();
        drop(held);
        let lease = queued.start().unwrap();
        let run = |dest: Destination| {
            dest.request(|via| {
                assert!(matches!(via, ReplyVia::Chat));
                "question".into()
            })
            .unwrap()
            .unwrap()
            .receive()
            .unwrap()
        };
        assert!(run(dest).contains("--model first --effort high"));
        drop(lease);
        let next = jobs.resolve_for_send(action, None).unwrap();
        let _lease = jobs.reserve(None, &next).unwrap().start().unwrap();
        assert!(run(next).contains("--model next --effort low"));
    }
}
