use crate::error::{Error, Result};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

/// One owner compares the two resources and reserves them together. Delivery
/// happens on the caller's worker, so independent subjects can run in parallel.
#[derive(Clone)]
pub struct Admission(Sender<Event>);

impl Default for Admission {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || run(rx));
        Self(tx)
    }
}

impl Admission {
    pub fn observe(
        &self,
        subject: SubjectKey,
        origin: Option<String>,
        done: impl Fn() -> bool + Send + 'static,
    ) {
        let _ = self.0.send(Event::Recover(subject, origin, Box::new(done)));
    }
    pub fn reserve(&self, subject: SubjectKey, origin: Option<String>) -> Result<Ticket> {
        let (answer, decision) = mpsc::channel();
        let (grant, ready) = mpsc::channel();
        self.0
            .send(Event::Reserve {
                request: Request {
                    subject: subject.clone(),
                    origin,
                    grant,
                },
                answer,
            })
            .map_err(|_| stopped())?;
        let (queued, serial) = decision.recv().map_err(|_| stopped())??;
        Ok(Ticket {
            queued,
            ready,
            lease: Lease {
                owner: self.clone(),
                serial: Some(serial),
            },
        })
    }
}

#[derive(Clone, Hash, Eq, PartialEq)]
pub struct SubjectKey(pub PathBuf, pub Option<String>);

pub struct Ticket {
    pub queued: bool,
    ready: Receiver<()>,
    lease: Lease,
}
impl Ticket {
    pub fn start(self) -> Result<Lease> {
        self.ready.recv().map_err(|_| stopped())?;
        Ok(self.lease)
    }
}

pub struct Lease {
    owner: Admission,
    serial: Option<u64>,
}
impl Lease {
    /// Native delivery can finish in a different process through a Farol CLI write.
    pub fn until(mut self, done: impl Fn() -> bool + Send + 'static) {
        if let Some(key) = self.serial.take() {
            let _ = self.owner.0.send(Event::Observe(key, Box::new(done)));
        }
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(key) = self.serial.take() {
            let _ = self.owner.0.send(Event::Release(key));
        }
    }
}
struct Request {
    subject: SubjectKey,
    origin: Option<String>,
    grant: Sender<()>,
}
type Done = Box<dyn Fn() -> bool + Send>;
enum Event {
    Recover(SubjectKey, Option<String>, Done),
    Reserve {
        request: Request,
        answer: Sender<Result<(bool, u64)>>,
    },
    Observe(u64, Done),
    Release(u64),
}
fn stopped() -> Error {
    Error::msg("The review queue stopped. Reopen the review.")
}
fn run(events: Receiver<Event>) {
    let mut active = HashMap::<u64, (SubjectKey, Option<String>, Option<Done>)>::new();
    let mut waiting = VecDeque::<(u64, Request)>::new();
    let mut sequence = 0;
    loop {
        let event = if waiting.is_empty() {
            match events.recv() {
                Ok(e) => Some(e),
                Err(_) => break,
            }
        } else {
            match events.recv_timeout(Duration::from_millis(200)) {
                Ok(e) => Some(e),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            }
        };
        active.retain(|_, (_, _, done)| !done.as_ref().is_some_and(|check| check()));
        match event {
            Some(Event::Reserve { request, answer }) => {
                let same_subject = active.values().any(|(s, _, _)| s == &request.subject)
                    || waiting.iter().any(|(_, r)| r.subject == request.subject);
                // A thread exposes one outstanding request in the review. The
                // draft form can await its own turn without overwriting it.
                if same_subject && request.subject.1.is_some() {
                    let _ = answer.send(Err(crate::agent::domain::AgentError::Busy.into()));
                } else {
                    let queued = same_subject
                        || request.origin.as_ref().is_some_and(|key| {
                            active.values().any(|(_, o, _)| o.as_ref() == Some(key))
                                || waiting.iter().any(|(_, r)| r.origin.as_ref() == Some(key))
                        });
                    sequence += 1;
                    if answer.send(Ok((queued, sequence))).is_ok() {
                        waiting.push_back((sequence, request));
                    }
                }
            }
            Some(Event::Recover(key, origin, done)) => {
                if !active.values().any(|(s, _, _)| s == &key)
                    && !waiting.iter().any(|(_, r)| r.subject == key)
                    && !done()
                {
                    sequence += 1;
                    active.insert(sequence, (key, origin, Some(done)));
                }
            }
            Some(Event::Release(serial)) => {
                active.remove(&serial);
                waiting.retain(|(i, _)| *i != serial);
            }
            Some(Event::Observe(serial, done)) => {
                if let Some(slot) = active.get_mut(&serial) {
                    slot.2 = Some(done);
                }
            }
            None => {}
        }
        let mut held_subjects = std::collections::HashSet::new();
        let mut held_origins = std::collections::HashSet::new();
        for (s, o, _) in active.values() {
            held_subjects.insert(s.clone());
            held_origins.extend(o.iter().cloned());
        }
        waiting.retain(|(serial, r)| {
            let blocked = held_subjects.contains(&r.subject)
                || r.origin.as_ref().is_some_and(|o| held_origins.contains(o));
            held_subjects.insert(r.subject.clone());
            held_origins.extend(r.origin.iter().cloned());
            if blocked {
                return true;
            }
            if r.grant.send(()).is_ok() {
                active.insert(*serial, (r.subject.clone(), r.origin.clone(), None));
            }
            false
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_threads_can_run_while_their_shared_origin_is_occupied() {
        let admission = Admission::default();
        let thread = |id: &str| SubjectKey(PathBuf::from("review"), Some(id.to_owned()));
        let origin = Some("codex-session".to_owned());
        let first = admission
            .reserve(thread("first"), origin.clone())
            .unwrap()
            .start()
            .unwrap();
        let queued = admission.reserve(thread("second"), origin).unwrap();
        assert!(queued.queued);
        assert!(
            admission.reserve(thread("first"), None).is_err(),
            "the thread is occupied across destinations"
        );
        for id in ["third", "fourth"] {
            let independent = admission.reserve(thread(id), None).unwrap();
            assert!(!independent.queued);
            let _started = independent.start().unwrap();
        }
        drop(first);
        queued.start().unwrap();
    }
}
