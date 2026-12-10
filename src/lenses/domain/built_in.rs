//! The lenses farol ships.
//!
//! Three are on for the pull request, one for each thing "Solving code review
//! at Anthropic" says stays with a person once machines do most of the
//! reading: deciding whether the change should exist, reviewing the risky code
//! and the patterns others will copy, and reading the evidence. Summary says
//! per block how its files relate, so the block is read as one piece rather
//! than file by file; Tests lists each file's cases; Smell is the one that
//! exists to open a file, and is empty on most. Each prompt asks for a few
//! lines, because lenses that take as long to read as the code have failed.

use super::{LensDefinition, LensGroup, LensId};

pub(super) struct BuiltIn {
    pub id: &'static str,
    pub title: &'static str,
    pub group: LensGroup,
    pub prompt: &'static str,
    pub enabled: bool,
    /// About how many lines an answer runs: shown to the session as a guide.
    pub about_lines: usize,
}

impl BuiltIn {
    pub fn definition(&self) -> LensDefinition {
        LensDefinition {
            id: LensId::parse(self.id).expect("built-in ids are well formed"),
            title: self.title.into(),
            group: self.group,
            prompt: self.prompt.into(),
            highlights: match self.id {
                "summary" => vec![super::HighlightSelection {
                    highlight_id: super::HighlightId::parse("focus").unwrap(),
                    additional_prompt: None,
                }],
                "smell" => vec![super::HighlightSelection {
                    highlight_id: super::HighlightId::parse("smell").unwrap(),
                    additional_prompt: None,
                }],
                _ => vec![],
            },
        }
    }
}

pub(super) fn built_in(id: &str) -> Option<&'static BuiltIn> {
    BUILT_IN.iter().find(|lens| lens.id == id)
}

pub(super) const BUILT_IN: &[BuiltIn] = &[
    BuiltIn {
        id: "overview",
        title: "Overview",
        group: LensGroup::Pr,
        prompt: "What this pull request makes the code do that it did not do before, why, and the one decision that shaped it. At most four sentences.",
        enabled: true,
        about_lines: 3,
    },
    BuiltIn {
        id: "risk",
        title: "Risk",
        group: LensGroup::Pr,
        prompt: "How risky this change is, low, medium or high, judged by what it touches rather than by who wrote it, and why. Name the sensitive paths it touches and any pattern others will copy. Do not list what it leaves alone. At most four sentences.",
        enabled: true,
        about_lines: 4,
    },
    BuiltIn {
        id: "evidence",
        title: "Evidence",
        group: LensGroup::Pr,
        prompt: "Report concrete findings and material gaps that could affect approval, from reviewing the diff in a subagent with a clean context. Give each finding its consequence, file and line, marked Important or Pre-existing; include broken repository instructions. If there are neither findings nor material gaps, say so in one sentence. Do not report commit hashes, passing tests or their counts, CI status, executed-command lists or completed-work checklists. A failed check matters only when it exposes a concrete issue or leaves a material question unanswered.",
        enabled: true,
        about_lines: 4,
    },
    BuiltIn {
        id: "summary",
        title: "Summary",
        group: LensGroup::Block,
        prompt: "What this block does and the decision behind it, in two or three sentences, for a reader who has never seen its types. Name the cost or the dropped alternative only when that is the point. Do not repeat the block context.",
        enabled: true,
        about_lines: 4,
    },
    BuiltIn {
        id: "tests",
        title: "Tests",
        group: LensGroup::File,
        prompt: "For a file with tests, only the tests a reviewer would ask about, one short line each: what the user does and sees, with its line cited. Never translate the test name or use the code vocabulary. Write an empty text for a file without tests.",
        enabled: true,
        about_lines: 12,
    },
    BuiltIn {
        id: "smell",
        title: "Smell",
        group: LensGroup::File,
        prompt: "Only for a file whose code has a smell the reviewer should see before approving: duplicated logic, a responsibility in the wrong layer, a hidden coupling, an abstraction with one use, a rule broken from CLAUDE.md or AGENTS.md. Say what the smell is and where, with its line, using the selected highlight to explain the concern. Write an empty text for every other file; style and naming are not smells.",
        enabled: true,
        about_lines: 3,
    },
    BuiltIn {
        id: "vocabulary",
        title: "Vocabulary",
        group: LensGroup::Pr,
        prompt: "The terms and types this pull request introduces or gives a new meaning to, each with what it is and where it lives. Only the ones a reader would stumble on.",
        enabled: false,
        about_lines: 6,
    },
    BuiltIn {
        id: "architecture",
        title: "Architecture",
        group: LensGroup::Block,
        prompt: "Where this block's files were put and why there, and what depends on what. Write an empty text for a block with nothing to say about it.",
        enabled: false,
        about_lines: 4,
    },
    BuiltIn {
        id: "security",
        title: "Security",
        group: LensGroup::Pr,
        prompt: "Review the changed code for security issues involving untrusted input, authentication, secrets or permissions. Report each concrete finding with its consequence and file/line. If no issue is identified, answer in one sentence; do not append a tour of safeguards or unchanged behavior.",
        enabled: false,
        about_lines: 1,
    },
];
