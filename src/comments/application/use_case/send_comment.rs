use crate::comments::application::Dispatch;
use crate::comments::domain::Purpose;
use crate::error::Result;

/// Hand one thread to the session that implemented the branch, for an answer:
/// now if the agent is free, or queued behind what it is on.
///
/// The browser sends an id and nothing else; the text is built from the
/// thread as stored, so the route cannot be used to put arbitrary words in
/// front of an agent that may be running without permission prompts.
#[derive(Clone)]
pub struct SendComment {
    dispatch: Dispatch,
}

impl SendComment {
    pub const ACTION: crate::config::domain::agents::AgentAction =
        crate::config::domain::agents::AgentAction {
            id: "thread.answer",
            label: "Answer a thread",
        };
    pub fn new(dispatch: Dispatch) -> Self {
        Self { dispatch }
    }

    /// Which harness a press would reach, for the button to say so — or none,
    /// and then there is no button.
    pub fn recipients(&self) -> Vec<crate::agent::domain::RecipientOption> {
        self.dispatch.recipients()
    }
    pub fn choices(&self) -> std::collections::BTreeMap<String, Option<String>> {
        self.dispatch.choices()
    }
    pub fn harness(&self) -> Option<String> {
        self.dispatch.available(&Self::ACTION)
    }

    /// The instruction is read when the thread goes, not when it is queued: a
    /// change made from the terminal counts on the next one that leaves. An
    /// unreadable configuration stops it instead of falling back to the
    /// default, which would put words the user replaced in front of the agent.
    pub fn execute(
        &self,
        id: &str,
        recipient: Option<crate::agent::domain::Recipient>,
    ) -> Result<()> {
        self.dispatch.submit(id, Purpose::Answer, None, recipient)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comments::application::{Dispatch, ReviewModes};
    use crate::comments::domain::{Author, Comment};
    use crate::config::domain::{SettingKey, SettingValue};
    use crate::diff::domain::Side;
    use crate::testing::{BrokenConfigRepository, FakeDiffSource, InMemoryModeStore};
    use std::sync::Arc;

    use crate::comments::application::testing::World;

    impl World {
        fn new() -> Self {
            World::over(
                crate::testing::FakePublisher::ready_at("head"),
                FakeDiffSource::with_paths(&["src/a.rs"]).with_line_count("src/a.rs", 200),
            )
        }

        fn send(&self) -> SendComment {
            SendComment::new(Dispatch::new(
                self.comments.clone(),
                self.agents(Some(self.channel.clone())),
                self.config.clone(),
                modes(),
                self.write_pending(),
            ))
        }

        fn instruct(&self, text: &str) {
            use crate::config::domain::ConfigRepository as _;
            let mut config = self.config.read().unwrap();
            config
                .set(
                    SettingKey::parse("send-instruction").unwrap(),
                    SettingValue::Text(text.into()),
                )
                .unwrap();
            self.config.write(&config).unwrap();
        }

        fn comment(&self) -> Comment {
            self.comments
                .add_lines("src/a.rs", Side::New, 82, 116, "Why this order?")
                .unwrap()
        }
    }

    #[test]
    fn the_message_carries_where_the_comment_is_its_id_and_the_default_instruction() {
        let world = World::new();
        let comment = world.comment();

        world.send().execute(&comment.id, None).unwrap();

        assert_eq!(
            world.channel.sent(),
            vec![format!(
                "A reviewer left a comment on this branch in farol (thread {id}):\n\nsrc/a.rs:82-116\n\nWhy this order?\n\nBefore you start, run `farol thread ack {id}` so the reviewer sees you are on it. Answer with `farol thread reply {id} --text '…'`, in single quotes: that is where the reviewer reads it.\n\nAnswer it, or change the code and say what you changed.\n\nThis is a self review of your branch. You may change the code to address the thread.",
                id = comment.id
            )]
        );
    }

    #[test]
    fn the_saved_instruction_follows_the_comment_and_a_change_counts_on_the_next_send() {
        let world = World::new();
        let comment = world.comment();

        world.instruct("Only answer. Leave it open.");
        world.send().execute(&comment.id, None).unwrap();
        world
            .comments
            .reply(&comment.id, Author::Agent("Claude Code".into()), "Done.")
            .unwrap();
        world.instruct("Fix it.");
        world.send().execute(&comment.id, None).unwrap();

        let sent = world.channel.sent();
        assert!(
            sent[0].contains("reads it.\n\nOnly answer. Leave it open.\n\n"),
            "{}",
            sent[0]
        );
        assert!(sent[1].contains("reads it.\n\nFix it.\n\n"), "{}", sent[1]);
    }

    #[test]
    fn an_empty_instruction_sends_only_the_fixed_part() {
        let world = World::new();
        let comment = world.comment();
        world.instruct("   ");

        world.send().execute(&comment.id, None).unwrap();

        assert!(
            world.channel.sent()[0]
                .contains("that is where the reviewer reads it.\n\nThis is a self review")
        );
    }

    #[test]
    fn a_send_marks_the_comment_as_waiting_and_a_follow_up_carries_the_conversation() {
        use crate::comments::domain::Stage;
        let world = World::new();
        let comment = world.comment();

        world.send().execute(&comment.id, None).unwrap();
        let waiting = world.comments.all().unwrap().comments[0]
            .conversation
            .waiting
            .clone();
        assert_eq!(
            waiting.map(|w| (w.on, w.stage)),
            Some(("Claude Code".into(), Stage::Sent))
        );

        world
            .comments
            .reply(
                &comment.id,
                Author::Agent("Claude Code".into()),
                "Because of X.",
            )
            .unwrap();
        world
            .comments
            .reply(&comment.id, Author::Reviewer, "And Y?")
            .unwrap();
        world.send().execute(&comment.id, None).unwrap();

        let second = &world.channel.sent()[1];
        assert!(
            second.contains("Claude Code: Because of X.\n\nReviewer: And Y?"),
            "a follow-up has to stand on its own: {second}"
        );
    }

    #[test]
    fn a_failed_send_leaves_the_comment_not_waiting() {
        let world = World::new();
        let comment = world.comment();
        let send = SendComment::new(Dispatch::new(
            world.comments.clone(),
            world.agents(Some(Arc::new(crate::testing::RefusingChannel))),
            world.config.clone(),
            modes(),
            world.write_pending(),
        ));

        assert!(send.execute(&comment.id, None).is_err());
        assert_eq!(
            world.comments.all().unwrap().comments[0]
                .conversation
                .waiting,
            None
        );
    }

    #[test]
    fn an_unreadable_configuration_refuses_to_send() {
        let world = World::new();
        let comment = world.comment();
        let send = SendComment::new(Dispatch::new(
            world.comments.clone(),
            world.agents(Some(world.channel.clone())),
            Arc::new(BrokenConfigRepository),
            modes(),
            world.write_pending(),
        ));

        assert!(send.execute(&comment.id, None).is_err());
        assert!(
            world.channel.sent().is_empty(),
            "the default must not go out in place of an instruction the user wrote"
        );
    }

    #[test]
    fn an_unknown_comment_sends_nothing_and_says_how_to_list_them() {
        let world = World::new();

        let error = world.send().execute("nope", None).unwrap_err();

        assert!(error.to_string().contains("farol thread list"), "{error}");
        assert!(world.channel.sent().is_empty());
    }

    #[test]
    fn without_a_session_the_refusal_points_back_to_copy() {
        let world = World::new();
        let comment = world.comment();
        let send = SendComment::new(Dispatch::new(
            world.comments.clone(),
            world.agents(None),
            world.config.clone(),
            modes(),
            world.write_pending(),
        ));

        assert_eq!(send.harness(), None);
        let error = send.execute(&comment.id, None).unwrap_err();
        assert!(error.to_string().contains("copy the comment"), "{error}");
    }

    #[test]
    fn a_peer_review_tells_the_agent_not_to_touch_the_code() {
        use crate::comments::domain::{ModeStore as _, ReviewMode, StoredMode};
        let world = World::new();
        let comment = world.comment();
        let store = Arc::new(InMemoryModeStore::default());
        store
            .write(&StoredMode {
                mode: ReviewMode::PeerReview,
                chosen: true,
                author: None,
            })
            .unwrap();
        world.instruct("Fix it.");
        let send = SendComment::new(Dispatch::new(
            world.comments.clone(),
            world.agents(Some(world.channel.clone())),
            world.config.clone(),
            ReviewModes::new(store),
            world.write_pending(),
        ));

        send.execute(&comment.id, None).unwrap();

        assert!(
            world.channel.sent()[0]
                .ends_with("do not change, commit or push code in this repository."),
            "the rule outranks the instruction in Settings"
        );
    }

    fn modes() -> ReviewModes {
        ReviewModes::new(Arc::new(InMemoryModeStore::default()))
    }
}
