use crate::agent::domain::AgentAddress;
use crate::error::Result;
use crate::review_sessions::domain::{ReviewInfo, ReviewRegistry, SessionError};
use std::path::Path;
use std::sync::Arc;

pub struct ConnectAgent {
    registry: Arc<dyn ReviewRegistry>,
}

impl ConnectAgent {
    pub fn new(registry: Arc<dyn ReviewRegistry>) -> Self {
        Self { registry }
    }

    pub fn execute(&self, root: &Path, agent: Option<AgentAddress>) -> Result<ReviewInfo> {
        let agent = agent.ok_or(SessionError::MissingAgent)?;
        for server in self.registry.servers()? {
            let Some(review) = server.reviews()?.into_iter().find(|r| r.root == root) else {
                continue;
            };
            server.connect_agent(&review.id, &agent)?;
            return Ok(review);
        }
        Err(SessionError::NotOpen.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeReviewRegistry;

    #[test]
    fn the_worktree_selects_the_review_even_when_another_server_answers_first() {
        let row = |name: &str| ReviewInfo {
            id: name.into(),
            repo: "cart".into(),
            alias: name.into(),
            key: name.into(),
            root: Path::new("/reviews").join(name),
            branch: "shipping".into(),
            base: "main".into(),
            available: true,
        };
        let registry = FakeReviewRegistry(vec![vec![row("other")], vec![row("here")]]);
        let connect = ConnectAgent::new(Arc::new(registry));
        let agent = AgentAddress::Codex {
            thread: "conversation".into(),
        };
        let review = connect
            .execute(Path::new("/reviews/here"), Some(agent))
            .unwrap();
        assert_eq!(
            review.id, "here",
            "the branch alone does not identify the checkout"
        );
    }

    #[test]
    fn a_shell_without_an_agent_is_refused_before_discovery() {
        let connect = ConnectAgent::new(Arc::new(FakeReviewRegistry(vec![])));
        assert!(matches!(
            connect.execute(Path::new("/work"), None),
            Err(crate::error::Error::Session(SessionError::MissingAgent))
        ));
    }
}
