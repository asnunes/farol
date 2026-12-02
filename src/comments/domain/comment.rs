use crate::comments::domain::{Purpose, Stage, Subject, Waiting};

/// Something the reviewer wrote about the change — a thread, on screen. About
/// a span of lines, a lens or a block's description: see [`Subject`].
///
/// Theirs, not the session's: the map carries what the author explained, and
/// this carries what the reader asked back. They sit in different files for the
/// same reason they read differently on screen.
///
/// Still called a comment here, though the screen says thread: the name is
/// what the store, the routes and the files on disk are all spelled in, and
/// renaming every one of them would buy nothing the screen's word does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub id: String,
    pub about: Subject,
    /// Markdown, kept as written.
    pub body: String,
    /// The comment for the pull request that came out of this thread, which
    /// lives in the reviewer's pending review on GitHub rather than here.
    ///
    /// Only its id is kept. The text and whether it went are GitHub's to say,
    /// so there is no copy to fall out of step with the page of the pull
    /// request, where the reviewer can edit it too.
    pub pending: Option<PendingRef>,
    /// What was said after the question, and whether an agent owes an answer.
    pub conversation: Conversation,
}

impl Comment {
    /// Handed to an agent; it owes something from here on — an answer, or a
    /// pending comment, which `purpose` says.
    pub fn sent(&mut self, to: &str, at: &str, purpose: Purpose) {
        self.conversation.answer_notice = None;
        self.conversation.waiting = Some(Waiting {
            on: to.to_string(),
            since: at.to_string(),
            target: Default::default(),
            origin_key: None,
            stage: Stage::Sent,
            purpose,
            note: None,
        });
    }

    /// Held back until the agent is done with what it was handed before, so
    /// a second request does not land in the middle of the first. `note` is
    /// what the reviewer added for this one request, kept until it goes.
    pub fn queued(&mut self, to: &str, at: &str, purpose: Purpose, note: Option<String>) {
        self.conversation.answer_notice = None;
        self.conversation.waiting = Some(Waiting {
            on: to.to_string(),
            since: at.to_string(),
            target: Default::default(),
            origin_key: None,
            stage: Stage::Queued,
            purpose,
            note,
        });
    }

    /// Handed to the agent and not yet answered: what a request behind it
    /// waits for.
    pub fn in_flight(&self) -> bool {
        self.conversation
            .waiting
            .as_ref()
            .is_some_and(|waiting| waiting.stage != Stage::Queued)
    }

    /// The agent says it has started. Kept even when farol never recorded a
    /// send — the agent may have been handed the comment some other way, and
    /// the reviewer is better told it is being worked on than not.
    pub fn acknowledged(&mut self, by: &str, at: &str) {
        if let Some(waiting) = self.conversation.waiting.as_mut() {
            if waiting.stage == Stage::Queued {
                return;
            }
            waiting.stage = Stage::Working;
            waiting.since = at.into();
            return;
        }
        self.conversation.answer_notice = None;
        self.conversation.waiting = Some(Waiting {
            on: by.into(),
            since: at.to_string(),
            target: Default::default(),
            origin_key: None,
            stage: Stage::Working,
            purpose: Purpose::Answer,
            note: None,
        });
    }

    /// Another turn. An agent's turn settles an answer it owed; the reviewer's
    /// does not, because writing back is not the same as sending. Nor does an
    /// agent's reply settle a pending comment it was asked for: talking about
    /// the comment is not writing it, and the badge would go away with nothing
    /// on the pull request.
    pub fn reply(&mut self, from: Author, body: &str, at: &str) {
        self.conversation.answer_notice = None;
        if matches!(from, Author::Agent(_)) && self.in_flight() && self.owes(Purpose::Answer) {
            self.conversation.waiting = None;
        }
        self.conversation.replies.push(Reply {
            from,
            body: body.trim().to_string(),
            at: at.to_string(),
        });
    }

    /// A pending comment now stands for this thread. It settles a pending
    /// comment the agent owed, and nothing else: an answer still owed is still
    /// owed.
    pub fn pending_written(&mut self, pending: PendingRef) {
        if self.in_flight() && self.owes(Purpose::Pending) {
            self.conversation.waiting = None;
        }
        self.pending = Some(pending);
    }

    fn owes(&self, purpose: Purpose) -> bool {
        self.conversation
            .waiting
            .as_ref()
            .is_some_and(|waiting| waiting.purpose == purpose)
    }

    /// What lands on the clipboard: enough for the answer to be read somewhere
    /// else without the file open.
    pub fn quoted(&self) -> String {
        format!("{}\n\n{}", self.at(), self.body.trim())
    }

    /// Where it sits, the way a person would say it.
    pub fn at(&self) -> String {
        self.about.at()
    }

    /// The same thread on the other column, for tests that need one.
    #[cfg(test)]
    pub fn on_side(mut self, side: crate::diff::domain::Side) -> Self {
        if let Subject::Lines(lines) = &mut self.about {
            lines.side = side;
        }
        self
    }
}

/// The exchange under a comment, oldest first, and what is pending.
///
/// A conversation rather than one answer: an agent's reply often settles one
/// thing and raises another, and sending a second comment about the same lines
/// would split one question across two places.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conversation {
    pub replies: Vec<Reply>,
    pub answer_notice: Option<String>,
    /// Set while an agent owes an answer; gone once it gives one.
    pub waiting: Option<Waiting>,
}

/// One turn after the question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub from: Author,
    /// Markdown, as written.
    pub body: String,
    /// Seconds since the epoch, as text: the same clock `viewed` is stamped with.
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Author {
    Reviewer,
    /// The agent, by the name of its harness: "Claude Code", "Codex".
    Agent(String),
}

/// Where a thread's comment for the pull request lives, and who wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingRef {
    /// GitHub's node id for the review comment.
    pub id: String,
    pub by: Author,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comments::domain::Lines;
    use crate::diff::domain::Side;

    fn comment(from: u32, to: u32) -> Comment {
        Comment {
            id: "1".into(),
            about: Subject::Lines(Lines {
                path: "src/a.rs".into(),
                side: Side::New,
                from,
                to,
            }),
            body: "  Why this order?  ".into(),
            pending: None,
            conversation: Conversation::default(),
        }
    }

    #[test]
    fn a_copied_comment_carries_where_it_was_about() {
        // Pasted into a chat or an issue, it has to stand on its own.
        assert_eq!(
            comment(82, 116).quoted(),
            "src/a.rs:82-116\n\nWhy this order?"
        );
    }

    #[test]
    fn a_comment_on_one_line_says_one_line() {
        assert_eq!(comment(82, 82).quoted(), "src/a.rs:82\n\nWhy this order?");
    }

    #[test]
    fn one_on_the_old_side_says_so_where_the_numbers_are() {
        // Line 82 exists on both sides of the same file. Pasted somewhere the
        // diff is not open, the numbers alone would send the reader to the
        // wrong one.
        let removed = crate::comments::domain::Comment::on_side(comment(82, 116), Side::Old);

        assert_eq!(removed.at(), "src/a.rs:82-116 (old)");
        assert_eq!(
            crate::comments::domain::Comment::on_side(comment(9, 9), Side::Old).at(),
            "src/a.rs:9 (old)"
        );
    }

    #[test]
    fn an_agents_reply_settles_what_it_owed_and_the_reviewers_does_not() {
        let mut one = comment(1, 1);
        one.sent("Claude Code", "10", Purpose::Answer);
        one.acknowledged("Claude Code", "11");
        assert_eq!(
            one.conversation.waiting.as_ref().unwrap().stage,
            Stage::Working
        );

        one.reply(Author::Reviewer, "And this?", "12");
        assert!(
            one.conversation.waiting.is_some(),
            "writing back is not sending: the agent still owes the first answer"
        );

        one.reply(Author::Agent("Claude Code".into()), "Because.", "13");
        assert_eq!(one.conversation.waiting, None);
        assert_eq!(one.conversation.replies.len(), 2);
    }

    #[test]
    fn each_wait_is_settled_only_by_what_it_was_waiting_for() {
        let mut one = comment(1, 1);
        one.sent("Codex", "10", Purpose::Pending);
        one.acknowledged("Codex", "11");
        one.reply(Author::Agent("Codex".into()), "Writing it now.", "12");
        assert!(
            one.conversation.waiting.is_some(),
            "a reply is not the pending comment the agent was asked for"
        );

        one.pending_written(PendingRef {
            id: "PRRC_1".into(),
            by: Author::Agent("Codex".into()),
        });
        assert_eq!(one.conversation.waiting, None);

        one.sent("Codex", "13", Purpose::Answer);
        one.pending_written(PendingRef {
            id: "PRRC_2".into(),
            by: Author::Reviewer,
        });
        assert!(
            one.conversation.waiting.is_some(),
            "the reviewer writing a pending comment does not answer for the agent"
        );
        assert_eq!(one.pending.unwrap().id, "PRRC_2");
    }
}
