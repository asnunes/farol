use super::{Admission, SubjectKey, Ticket};
use crate::agent::domain::{
    AgentChannel, AgentError, AgentTarget, CapturedReply, ModelOptions, Provider, ProviderRuntime,
    Recipient, RecipientOption, ReplyVia,
};
use crate::config::{application::AgentSettings, domain::agents::AgentAction};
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

    pub fn recipients(&self) -> Vec<RecipientOption> {
        let mut options = Vec::new();
        if let Some((_, origin)) = &self.origin
            && origin.has_route()
        {
            options.push(RecipientOption {
                harness: origin.harness().into(),
                model: None,
                effort: None,
                default_for: vec![],
                recipient: Recipient::Origin {},
                label: format!("Original session · {}", origin.harness()),
            });
        }
        // Settings reports a broken provider file. Reading local threads still
        // works, and the original session remains a usable destination.
        if let Ok(providers) = self.settings.available_providers() {
            for (id, provider, catalog) in providers {
                let default = catalog
                    .models
                    .into_iter()
                    .find(|model| model.provider_default);
                let (model, effort) = default
                    .map(|model| (model.resolved_label, model.default_effort))
                    .unwrap_or_default();
                options.push(RecipientOption {
                    harness: provider.harness.name().into(),
                    label: provider.label,
                    recipient: Recipient::Independent { provider: id },
                    default_for: vec![],
                    model,
                    effort,
                });
            }
        }
        for action in self.settings.actions() {
            let Ok(target) = self.settings.target(action) else {
                continue;
            };
            for option in &mut options {
                let is_default = match (&option.recipient, &target) {
                    (Recipient::Origin {}, AgentTarget::Origin {}) => true,
                    (
                        Recipient::Independent { provider: a },
                        AgentTarget::Independent { provider: b, .. },
                    ) => a == b,
                    _ => false,
                };
                if is_default {
                    option.default_for.push(action.id.into());
                }
            }
        }
        options
    }

    pub fn resolve_for_send(
        &self,
        action: &AgentAction,
        recipient: Option<Recipient>,
    ) -> Result<Destination> {
        let saved = self.settings.target(action)?;
        self.from_target(match recipient {
            Some(r) => r.for_send(saved),
            None => saved,
        })
    }

    pub fn choices(&self) -> std::collections::BTreeMap<String, Option<String>> {
        self.settings
            .actions()
            .iter()
            .map(|a| {
                (
                    a.id.into(),
                    self.resolve(a).ok().and_then(|d| match &d {
                        Destination::Origin { channel, .. } if !channel.has_route() => None,
                        _ => Some(d.name().into()),
                    }),
                )
            })
            .collect()
    }

    pub fn resolve(&self, action: &AgentAction) -> Result<Destination> {
        self.resolve_for_send(action, None)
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

    pub fn observe_draft(
        &self,
        drafts: Arc<dyn crate::comments::domain::PullDraftStore>,
    ) -> Result<()> {
        if let Some(key) = drafts.waiting_origin()? {
            self.admission.observe(
                SubjectKey(self.review.clone(), None),
                Some(key),
                move || drafts.waiting_origin().is_ok_and(|v| v.is_none()),
            );
        }
        Ok(())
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
    use crate::comments::application::GeneratePullDraft;

    #[test]
    fn queued_work_uses_the_model_and_effort_from_acceptance() {
        let dir = tempfile::tempdir().unwrap();
        let executable = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/direct-provider.sh");
        let path = dir.path().join("agents");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("providers.json"),serde_json::json!({"local":{"harness":"claude-code","label":"Local","executable":executable,"env":{"FAROL_TEST_RETURN_ARGS":"1"}}}).to_string()).unwrap();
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
        let choice = |model: &str, effort: &str| AgentTarget::Independent {
            provider: "local".into(),
            options: ModelOptions {
                model: Some(model.into()),
                effort: Some(effort.into()),
                manual: false,
            },
        };
        let action = &GeneratePullDraft::ACTION;
        store.save(action, &choice("first", "high")).unwrap();
        let dest = jobs.resolve(action).unwrap();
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
        let next = jobs.resolve(action).unwrap();
        let _lease = jobs.reserve(None, &next).unwrap().start().unwrap();
        assert!(run(next).contains("--model next --effort low"));
    }
}
