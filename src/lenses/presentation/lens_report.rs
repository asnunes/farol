//! Lenses laid out for the terminal — mostly for the session that writes them.

use std::fmt::{self, Display};

use crate::lenses::application::{Pending, Why};
use crate::lenses::domain::{LensAnswer, LensCatalog, LensGroup, LensTarget};

/// The work the session owes, with everything it needs to do it: the prompt,
/// the rules farol holds every answer to, and the command for each target.
pub struct PendingReport<'a>(pub &'a [Pending]);

impl Display for PendingReport<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return writeln!(f, "Every lens is written and up to date.");
        }
        writeln!(f, "{}", RULES)?;
        let mut last = None;
        for pending in self.0 {
            if last != Some(&pending.lens.id) {
                writeln!(
                    f,
                    "\n{}  \"{}\"  ({})",
                    pending.lens.id,
                    pending.lens.title,
                    written(pending.lens.group)
                )?;
                writeln!(f, "  instructionsVersion: {}", pending.instructions_version)?;
                writeln!(f, "  asks: {}", pending.lens.prompt)?;
                for selection in &pending.lens.highlights {
                    if let Some(highlight) = pending
                        .highlights
                        .iter()
                        .find(|h| h.id == selection.highlight_id)
                    {
                        writeln!(
                            f,
                            "  highlight {}: {}\n  additional: {}",
                            highlight.id,
                            highlight.prompt,
                            selection.additional_prompt.as_deref().unwrap_or("")
                        )?;
                    }
                }
                writeln!(
                    f,
                    "  length: about {} lines, a guide and not a limit",
                    pending.lens.about_lines()
                )?;
                last = Some(&pending.lens.id);
            }
            let (id, at) = (&pending.lens.id, flag(&pending.target));
            match pending.why {
                Why::Missing => writeln!(
                    f,
                    "  not written: farol lens write {id}{at} --input answer.json"
                )?,
                Why::Outdated => writeln!(
                    f,
                    "  outdated: if it still holds, farol lens keep {id}{at} --instructions-version {}; if not, farol lens write {id}{at} --input answer.json",
                    pending.instructions_version
                )?,
            }
        }
        Ok(())
    }
}

/// One line for `map derive` and `map check`: updating the map is when the
/// lenses are reviewed, so the session is told there is work left.
pub struct LensReminder<'a>(pub &'a [Pending]);

impl Display for LensReminder<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.len() {
            0 => Ok(()),
            1 => writeln!(f, "1 lens to review — run `farol lens pending`."),
            n => writeln!(f, "{n} lenses to review — run `farol lens pending`."),
        }
    }
}

/// The catalog, grouped as Settings shows it.
pub struct CatalogReport<'a>(pub &'a LensCatalog);

impl Display for CatalogReport<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for group in [LensGroup::Pr, LensGroup::Block, LensGroup::File] {
            writeln!(f, "{}:", heading(group))?;
            for entry in self
                .0
                .all()
                .into_iter()
                .filter(|e| e.definition.group == group)
            {
                let state = if entry.enabled { "on " } else { "off" };
                writeln!(
                    f,
                    "  [{state}] {}  \"{}\"",
                    entry.definition.id, entry.definition.title
                )?;
                writeln!(f, "        {}", entry.definition.prompt)?;
                for selection in &entry.definition.highlights {
                    writeln!(
                        f,
                        "        highlight {} · {}",
                        selection.highlight_id,
                        selection
                            .additional_prompt
                            .as_deref()
                            .unwrap_or("global prompt")
                    )?;
                }
            }
        }
        for problem in self.0.problems() {
            writeln!(f, "{problem}")?;
        }
        Ok(())
    }
}

/// One answer, as written.
pub struct AnswerReport<'a>(pub &'a LensAnswer);

impl Display for AnswerReport<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let answer = self.0;
        writeln!(
            f,
            "{} on {}, written at {}",
            answer.lens,
            answer.target,
            crate::shared::short(&answer.written_at)
        )?;
        if answer.is_empty() {
            return writeln!(f, "(empty: the lens does not apply here)");
        }
        writeln!(f, "written instructionsVersion: {}", answer.prompt_hash)?;
        writeln!(f, "\n{}", answer.text.trim())?;
        Ok(())
    }
}

const RULES: &str = concat!(
    "Answer only the configured question. Every passage must help the reviewer understand, ",
    "decide or skip another reading; remove the rest and explain each fact once. Start with ",
    "one short paragraph and expand only for a material decision, consequence or risk. Keep ",
    "complete sentences and causal connections in the map's language. Overall explanations ",
    "describe behavior; local mechanics belong in blocks. Risk answers name failure modes, ",
    "not passing-test inventories. A findings question with no findings needs one sentence, ",
    "not a safeguards tour. When evidence is requested, report concrete findings or material ",
    "gaps. Do not put commit hashes, passing-test results or counts, CI status, ",
    "executed-command lists or completed-work checklists in review prose. A failed check ",
    "belongs only when it reveals a concrete issue or leaves a material question open. Never ",
    "move a disabled lens's content into another answer. Omit section inventories and ",
    "narration about the report itself. Approximate line counts are not a target. Follow the ",
    "configured prompt’s sentence limits without compressing the wording. Cite declared ",
    "references with [label](ref:id) and use only selected highlights, with a concrete ",
    "reason. Initial disclosure comes from configuration. An empty answer means this lens ",
    "does not apply; file answers longer than the change are refused. Each linked phrase must ",
    "be supported by the exact code it cites; exclude unrelated lines and use separate ",
    "references when a sentence names separate pieces of code. Before delivery, edit the ",
    "whole report for repetition and unnecessary reading, and check each reference against ",
    "its phrase. Give the independent reviewer the code behind every reference and resolve ",
    "mismatches before opening the review. Writing or keeping an answer changes no code or ",
    "reader progress.",
);

fn written(group: LensGroup) -> &'static str {
    match group {
        LensGroup::Pr => "once for the pull request",
        LensGroup::Block => "once per block",
        LensGroup::File => "once per file it applies to",
    }
}

fn heading(group: LensGroup) -> &'static str {
    match group {
        LensGroup::Pr => "PR",
        LensGroup::Block => "Block",
        LensGroup::File => "File",
    }
}

fn flag(target: &LensTarget) -> String {
    match target {
        LensTarget::Pr => String::new(),
        LensTarget::Block { slug } => format!(" --block {slug}"),
        LensTarget::File { path } => format!(" --file {path}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_is_listed_by_group_with_what_is_on() {
        let out = CatalogReport(&LensCatalog::default()).to_string();

        assert!(out.starts_with("PR:"), "{out}");
        assert!(out.contains("[on ] overview"), "{out}");
        assert!(out.contains("[off] vocabulary"), "{out}");
        assert!(out.contains("File:\n  [on ] tests"), "{out}");
    }
}
