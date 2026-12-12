use super::{Admission, SubjectKey, Ticket};
use crate::agent::domain::{
    AgentChannel, AgentDomain, AgentError, AgentTarget, CapturedReply, ProviderDirectory,
    Recipient, RecipientOption, ReplyVia, SelectedProvider,
};
use crate::error::Result;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
pub struct AgentWork {
    providers: Arc<dyn ProviderDirectory>,
    admission: Admission,
    root: PathBuf,
    review: PathBuf,
    origin: Option<(String, Arc<dyn AgentChannel>)>,
}

impl AgentWork {
    pub fn new(
        providers: Arc<dyn ProviderDirectory>,
        admission: Admission,
        root: PathBuf,
        review: PathBuf,
        origin: Option<(String, Arc<dyn AgentChannel>)>,
    ) -> Self {
        Self {
            providers,
            admission,
            root,
            review,
            origin,
        }
    }

    pub fn recipients(&self) -> Vec<RecipientOption> {
        let mut options = Vec::new();
        if let Some((_, channel)) = &self.origin
            && channel.has_route()
        {
            options.push(RecipientOption {
                domain: AgentDomain::Ask,
                harness: channel.harness().into(),
                model: None,
                effort: None,
                recipient: Recipient::Origin {},
                label: "Original session".into(),
            });
        }
        // A broken preferences file must not hide the linked session.
        options.extend(self.providers.choices().unwrap_or_default());
        options
    }

    pub fn resolve_for_send(
        &self,
        domain: AgentDomain,
        recipient: Option<Recipient>,
    ) -> Result<Destination> {
        if let Some(recipient) = recipient {
            return self.resolve(domain, recipient);
        }
        for option in self.recipients().into_iter().filter(|o| o.domain == domain) {
            if let Ok(destination) = self.resolve(domain, option.recipient) {
                return Ok(destination);
            }
        }
        if domain.allows_origin() {
            return self.from_target(AgentTarget::Origin {});
        }
        Err(AgentError::NoProvider.into())
    }

    pub fn from_target(&self, target: AgentTarget) -> Result<Destination> {
        match target {
            AgentTarget::Origin {} => {
                let (key, channel) = self.origin.as_ref().ok_or(AgentError::NoSession)?;
                Ok(Destination::Origin {
                    key: key.clone(),
                    channel: channel.clone(),
                })
            }
            AgentTarget::Independent { provider, options } => Ok(Destination::Independent {
                selected: self.providers.restore(&provider, options)?,
                root: self.root.clone(),
            }),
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

    fn resolve(&self, domain: AgentDomain, recipient: Recipient) -> Result<Destination> {
        match recipient {
            Recipient::Origin {} if !domain.allows_origin() => {
                Err(AgentError::IndependentRequired.into())
            }
            Recipient::Origin {} => self.from_target(AgentTarget::Origin {}),
            Recipient::Independent { provider } => Ok(Destination::Independent {
                selected: self.providers.select(domain, &provider)?,
                root: self.root.clone(),
            }),
        }
    }
}

pub enum Destination {
    Origin {
        key: String,
        channel: Arc<dyn AgentChannel>,
    },
    Independent {
        selected: SelectedProvider,
        root: PathBuf,
    },
}
impl Destination {
    pub fn name(&self) -> &str {
        match self {
            Self::Origin { channel, .. } => channel.harness(),
            Self::Independent { selected, .. } => &selected.provider.label,
        }
    }
    pub fn target(&self) -> AgentTarget {
        match self {
            Self::Origin { .. } => AgentTarget::Origin {},
            Self::Independent { selected, .. } => AgentTarget::Independent {
                provider: selected.id.clone(),
                options: selected.options.clone(),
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
            Self::Independent { selected, root } => {
                let SelectedProvider {
                    runtime,
                    provider,
                    options,
                    ..
                } = selected;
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
    use crate::agent::domain::ModelOptions;
    use crate::agent::domain::ReplyVia;
    use crate::testing::FakeProviders;

    #[test]
    fn queued_work_uses_the_model_and_effort_from_acceptance() {
        let admission = Admission::default();
        let jobs_for = |model: &str, effort: &str| {
            let options =
                ModelOptions::new(Some(model.into()), Some(effort.into()), false).unwrap();
            AgentWork::new(
                Arc::new(FakeProviders(Some(options))),
                admission.clone(),
                PathBuf::new(),
                PathBuf::new(),
                None,
            )
        };
        let jobs = jobs_for("first", "high");
        let action = AgentDomain::PullRequest;
        let dest = jobs.resolve_for_send(action, None).unwrap();
        let held = jobs.reserve(None, &dest).unwrap().start().unwrap();
        let queued = jobs.reserve(None, &dest).unwrap();
        assert!(queued.queued, "the first draft occupies the same subject");
        let jobs = jobs_for("next", "low");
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
        assert_eq!(run(dest), "first high");
        drop(lease);
        let next = jobs.resolve_for_send(action, None).unwrap();
        let _lease = jobs.reserve(None, &next).unwrap().start().unwrap();
        assert_eq!(run(next), "next low");
    }
}
