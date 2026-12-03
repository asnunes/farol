use crate::error::{Error, Result};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

/// One owner compares the two resources and reserves them together. Delivery
/// happens on the caller's worker, so independent subjects can run in parallel.
#[derive(Clone)]
pub struct Admission(Sender<Event>);

impl Default for Admission {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || Queue::default().run(rx));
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

#[derive(Default)]
struct Queue {
    active: HashMap<u64, ActiveRequest>,
    waiting: VecDeque<(u64, Request)>,
    sequence: u64,
}

struct ActiveRequest {
    subject: SubjectKey,
    origin: Option<String>,
    done: Option<Done>,
}

impl Queue {
    fn run(mut self, events: Receiver<Event>) {
        loop {
            let event = self.next_event(&events);
            if matches!(event, Err(RecvTimeoutError::Disconnected)) {
                break;
            }
            self.release_completed();
            if let Ok(event) = event {
                self.handle(event);
            }
            self.start_ready_requests();
        }
    }

    fn next_event(&self, events: &Receiver<Event>) -> std::result::Result<Event, RecvTimeoutError> {
        if self.waiting.is_empty() {
            return events.recv().map_err(|_| RecvTimeoutError::Disconnected);
        }
        events.recv_timeout(Duration::from_millis(200))
    }

    fn release_completed(&mut self) {
        self.active
            .retain(|_, active| !active.done.as_ref().is_some_and(|done| done()));
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Reserve { request, answer } => self.reserve(request, answer),
            Event::Recover(subject, origin, done) => self.recover(subject, origin, done),
            Event::Release(serial) => {
                self.active.remove(&serial);
                self.waiting.retain(|(id, _)| *id != serial);
            }
            Event::Observe(serial, done) => {
                if let Some(active) = self.active.get_mut(&serial) {
                    active.done = Some(done);
                }
            }
        }
    }

    fn reserve(&mut self, request: Request, answer: Sender<Result<(bool, u64)>>) {
        let same_subject = self.has_subject(&request.subject);
        // A thread exposes one outstanding request. Drafts can wait in order.
        if same_subject && request.subject.1.is_some() {
            let _ = answer.send(Err(crate::agent::domain::AgentError::Busy.into()));
            return;
        }
        let queued = same_subject
            || request
                .origin
                .as_deref()
                .is_some_and(|origin| self.has_origin(origin));
        self.sequence += 1;
        if answer.send(Ok((queued, self.sequence))).is_ok() {
            self.waiting.push_back((self.sequence, request));
        }
    }

    fn recover(&mut self, subject: SubjectKey, origin: Option<String>, done: Done) {
        if self.has_subject(&subject) || done() {
            return;
        }
        self.sequence += 1;
        self.active.insert(
            self.sequence,
            ActiveRequest {
                subject,
                origin,
                done: Some(done),
            },
        );
    }

    fn has_subject(&self, subject: &SubjectKey) -> bool {
        self.active.values().any(|r| &r.subject == subject)
            || self.waiting.iter().any(|(_, r)| &r.subject == subject)
    }

    fn has_origin(&self, origin: &str) -> bool {
        self.active
            .values()
            .any(|r| r.origin.as_deref() == Some(origin))
            || self
                .waiting
                .iter()
                .any(|(_, r)| r.origin.as_deref() == Some(origin))
    }

    fn start_ready_requests(&mut self) {
        let mut subjects = HashSet::new();
        let mut origins = HashSet::new();
        for active in self.active.values() {
            subjects.insert(active.subject.clone());
            origins.extend(active.origin.iter().cloned());
        }
        self.waiting.retain(|(serial, request)| {
            let blocked = subjects.contains(&request.subject)
                || request
                    .origin
                    .as_ref()
                    .is_some_and(|origin| origins.contains(origin));
            // Even a waiting request has priority over later ones that need either resource.
            subjects.insert(request.subject.clone());
            origins.extend(request.origin.iter().cloned());
            if blocked {
                return true;
            }
            if request.grant.send(()).is_ok() {
                self.active.insert(
                    *serial,
                    ActiveRequest {
                        subject: request.subject.clone(),
                        origin: request.origin.clone(),
                        done: None,
                    },
                );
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
