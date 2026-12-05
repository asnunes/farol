//! How a thread is written as markdown, and read back.
//!
//! Apart from the store, which only knows where the files are: this is the
//! format, and the store is the folder. A change to how a header line is
//! spelled is a change here and nowhere else.

use crate::comments::domain::{
    Author, Comment, Conversation, Lines, PendingRef, Purpose, Reply, Stage, Subject, Unread,
    Unreadable, Waiting,
};
use crate::diff::domain::Side;
use crate::lenses::domain::{LensGroup, LensId, LensTarget};
use crate::map::domain::Slug;

/// The file a thread is kept as.
pub(crate) fn render(comment: &Comment) -> String {
    let pending = match &comment.pending {
        Some(PendingRef {
            id,
            by: Author::Reviewer,
        }) => format!("pending: {id} reviewer\n"),
        Some(PendingRef {
            id,
            by: Author::Agent(name),
        }) => format!("pending: {id} agent {name}\n"),
        None => String::new(),
    };
    // The purpose on a line of its own, and only when it is not an answer:
    // every file written before there was a second purpose reads as it did.
    let waiting = match &comment.conversation.waiting {
        Some(w) => {
            format!(
                "waiting: {} {} {}\n{}",
                stage(w.stage),
                w.since,
                w.on,
                match w.purpose {
                    Purpose::Answer => "",
                    Purpose::Pending => "waiting-for: pending\n",
                }
            ) + &w
                .note
                .as_ref()
                .and_then(|note| serde_json::to_string(note).ok())
                .map(|note| format!("waiting-note: {note}\n"))
                .unwrap_or_default()
        }
        None => String::new(),
    };
    let notice = comment
        .conversation
        .answer_notice
        .as_ref()
        .map(|text| format!("answer-notice: {text}\n"))
        .unwrap_or_default();
    let destination = comment
        .conversation
        .waiting
        .as_ref()
        .map(|w| {
            format!(
                "destination: {}\n",
                serde_json::to_string(&(&w.target, &w.origin_key))
                    .expect("serializable destination")
            )
        })
        .unwrap_or_default();
    let header = format!("{pending}{waiting}{destination}{notice}");
    // Each turn under a marker a markdown viewer does not draw, so the file
    // still reads as prose in an editor and the turns stay apart.
    let replies: String = comment
        .conversation
        .replies
        .iter()
        .map(|reply| {
            let who = match &reply.from {
                Author::Reviewer => format!("reviewer {}", reply.at),
                Author::Agent(name) => format!("agent {} {name}", reply.at),
            };
            format!("\n{REPLY}{who} -->\n\n{}\n", reply.body.trim())
        })
        .collect();
    // The side is written every time, including the one that is the default.
    // This is a file somebody opens and edits, and a key that appears only
    // sometimes is a key they have to know about before they can use it.
    format!(
        "---\n{}{header}---\n\n{}\n",
        about(&comment.about),
        comment.body.trim()
    ) + &replies
}

/// The header lines that say what a thread is about, one shape per subject.
fn about(subject: &Subject) -> String {
    match subject {
        Subject::Lines(lines) => format!(
            "path: {}\nside: {}\nlines: {}-{}\n",
            lines.path, lines.side, lines.from, lines.to
        ),
        Subject::Lens { lens, target } => format!(
            "lens: {lens}\non: {}\n",
            match target {
                LensTarget::Pr => "pr".to_string(),
                LensTarget::Block { slug } => format!("block {slug}"),
                LensTarget::File { path } => format!("file {path}"),
            }
        ),
        Subject::Block { slug } => format!("block: {slug}\n"),
    }
}

/// `pr`, `block <slug>` or `file <path>`: what a lens thread's lens is on.
fn lens_on(raw: &str) -> Option<LensTarget> {
    let (group, rest) = raw.split_once(' ').unwrap_or((raw, ""));
    let rest = rest.trim();
    // Over the groups rather than over the words, so a group added later
    // stops this compiling until it can be read back.
    match LensGroup::parse(group).ok()? {
        LensGroup::Pr => rest.is_empty().then_some(LensTarget::Pr),
        LensGroup::Block => Some(LensTarget::Block {
            slug: Slug::parse(rest).ok()?,
        }),
        LensGroup::File => (!rest.is_empty()).then(|| LensTarget::File {
            path: rest.to_string(),
        }),
    }
}

/// Where a turn of the conversation starts in the file.
const REPLY: &str = "<!-- farol:reply ";

/// A stage as its serde name, and back: one derive spells both, so a stage
/// added later is read the way it is written instead of as unknown.
fn stage(stage: Stage) -> String {
    serde_json::to_value(stage)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn stage_of(raw: &str) -> Option<Stage> {
    serde_json::from_value(serde_json::Value::String(raw.to_string())).ok()
}

/// `sent 1734567 Claude Code`: the stage, when, and the harness, which may
/// have spaces in its name and so goes last.
fn waiting(raw: &str) -> Option<Waiting> {
    let mut parts = raw.splitn(3, ' ');
    let stage = stage_of(parts.next()?)?;
    let since = parts.next()?.to_string();
    let on = parts.next().unwrap_or("agent").trim().to_string();
    Some(Waiting {
        on,
        since,
        stage,
        target: Default::default(),
        origin_key: None,
        purpose: Purpose::Answer,
        note: None,
    })
}

/// `PRRC_kw 1 reviewer` or `PRRC_kw agent Claude Code`: the id GitHub gave the
/// comment, then who wrote it.
fn pending(raw: &str) -> Option<PendingRef> {
    let mut parts = raw.splitn(3, ' ');
    let id = parts.next()?.to_string();
    let by = author(parts.next()?, parts.next())?;
    Some(PendingRef { id, by })
}

/// `reviewer`, or `agent` and the harness's name: who wrote a turn or a
/// pending comment, read the one way both are written.
fn author(kind: &str, name: Option<&str>) -> Option<Author> {
    match kind {
        "reviewer" => Some(Author::Reviewer),
        "agent" => Some(Author::Agent(name.unwrap_or("agent").trim().to_string())),
        _ => None,
    }
}

/// The question, then each turn under its marker. A marker that cannot be read
/// is kept as part of the turn before it rather than dropping what follows.
fn conversation(body: &str) -> (String, Vec<Reply>) {
    let mut question = String::new();
    let mut replies: Vec<Reply> = Vec::new();
    for line in body.lines() {
        let turn = line
            .strip_prefix(REPLY)
            .and_then(|rest| rest.strip_suffix("-->"))
            .and_then(|who| {
                let mut parts = who.trim().splitn(3, ' ');
                let kind = parts.next()?;
                let at = parts.next()?.to_string();
                let from = author(kind, parts.next())?;
                Some(Reply {
                    from,
                    body: String::new(),
                    at,
                })
            });
        match (turn, replies.last_mut()) {
            (Some(turn), _) => replies.push(turn),
            (None, Some(last)) => {
                last.body.push_str(line);
                last.body.push('\n');
            }
            (None, None) => {
                question.push_str(line);
                question.push('\n');
            }
        }
    }
    for reply in &mut replies {
        reply.body = reply.body.trim().to_string();
    }
    (question.trim().to_string(), replies)
}

/// The header, then the prose. Written by hand rather than with a yaml crate:
/// a handful of keys does not justify a dependency, and a file a person edited
/// by hand and got slightly wrong should be skipped, not fatal.
///
/// Anything in the header that is not one of the keys it knows is passed over: a
/// key from an older farol, a line somebody was drafting, a blank one. Only the
/// facts it needs can stop it — and when they do, what survived comes back so
/// the reviewer is told in their own terms rather than in file names.
pub(crate) fn parse(id: &str, file: String, raw: &str) -> std::result::Result<Comment, Unreadable> {
    let unreadable = |why, about: Option<String>, body: &str| Unreadable {
        file: file.clone(),
        about,
        excerpt: excerpt(body),
        why,
    };

    let Some((head, body)) = raw
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
    else {
        // Nothing to read but the prose, which is all the reviewer has left to
        // recognise it by.
        return Err(unreadable(Unread::NoHeader, None, raw));
    };

    let mut path = None;
    let mut lens = None;
    let mut on = None;
    let mut block = None;
    let mut side = None;
    let mut lines = None;
    let mut pending_ref = None;
    let mut owed = None;
    let mut destination: (crate::agent::domain::AgentTarget, Option<String>) = Default::default();
    let mut answer_notice = None;
    let mut purpose = Purpose::Answer;
    let mut note: Option<String> = None;
    // `published:` from 2.0.0-rc.1 falls through with the other unknown keys:
    // that comment went out with a review nothing here can edit any more.
    for (key, value) in head.lines().filter_map(|line| line.split_once(':')) {
        match key.trim() {
            "path" => path = Some(value.trim().to_string()),
            "lens" => lens = Some(value.trim().to_string()),
            "on" => on = Some(value.trim().to_string()),
            "block" => block = Some(value.trim().to_string()),
            "side" => side = Some(value.trim().to_string()),
            "lines" => lines = Some(value.trim().to_string()),
            "pending" => pending_ref = pending(value.trim()),
            "answer-notice" => answer_notice = Some(value.trim().to_string()),
            "destination" => {
                destination = serde_json::from_str(value.trim())
                    .map_err(|_| unreadable(Unread::BadDestination, None, body))?
            }
            "waiting" => owed = waiting(value.trim()),
            "waiting-for" if value.trim() == "pending" => purpose = Purpose::Pending,
            // On one line as a JSON string, so a note of several lines cannot
            // end the header.
            "waiting-note" => note = serde_json::from_str(value.trim()).ok(),
            _ => {}
        }
    }
    let owed = owed.map(|waiting| Waiting {
        purpose,
        note,
        target: destination.0,
        origin_key: destination.1,
        ..waiting
    });
    let (question, replies) = conversation(body);
    let thread = |about| Comment {
        id: id.to_string(),
        about,
        body: question.clone(),
        pending: pending_ref.clone(),
        conversation: Conversation {
            replies: replies.clone(),
            waiting: owed.clone(),
            answer_notice: answer_notice.clone(),
        },
    };

    if let Some(lens) = lens {
        let subject = LensId::parse(&lens)
            .ok()
            .zip(on.as_deref().and_then(lens_on))
            .map(|(lens, target)| Subject::Lens { lens, target });
        return subject
            .map(thread)
            .ok_or_else(|| unreadable(Unread::BadSubject, Some(format!("lens {lens}")), body));
    }
    if let Some(block) = block {
        return Slug::parse(&block)
            .map(|slug| thread(Subject::Block { slug }))
            .map_err(|_| unreadable(Unread::BadSubject, Some(format!("block {block}")), body));
    }

    let Some(path) = path else {
        return Err(unreadable(Unread::NoPath, None, body));
    };
    // No side is the new one: every comment farol wrote before it could write
    // any other was about the file as it now reads, so reading those files that
    // way is reading them correctly rather than defaulting. A side that is
    // there and says something else is a different matter — it is skipped and
    // named, because putting the comment on the wrong column is worse than
    // telling the reviewer one file needs a look.
    let side = match side.as_deref() {
        None => Side::New,
        Some(raw) => match Side::parse(raw) {
            Some(side) => side,
            None => return Err(unreadable(Unread::BadSide, Some(path), body)),
        },
    };
    let range = lines
        .as_deref()
        .map(|l| l.split_once('-').unwrap_or((l, l)))
        .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
    let Some((from, to)) = range else {
        return Err(unreadable(Unread::NoLines, Some(path), body));
    };

    Ok(thread(Subject::Lines(Lines {
        path,
        side,
        from,
        to,
    })))
}

/// How much of a comment it takes to recognise it. One line, because that is
/// what a chip and a terminal row have room for, and the first line of a
/// comment is where people put the question.
const EXCERPT: usize = 60;

fn excerpt(body: &str) -> Option<String> {
    let line = body.trim().lines().next()?.trim();
    if line.is_empty() {
        return None;
    }
    match line.chars().count() > EXCERPT {
        true => Some(line.chars().take(EXCERPT).collect::<String>() + "…"),
        false => Some(line.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lens_target_and_every_stage_reads_back_as_it_was_written() {
        // The reader used to be a list of words beside the writer's match, so a
        // variant added to one was written and then read as unknown.
        for target in [
            LensTarget::Pr,
            LensTarget::Block {
                slug: Slug::parse("core").unwrap(),
            },
            LensTarget::File {
                path: "src/a b.rs".into(),
            },
        ] {
            let header = about(&Subject::Lens {
                lens: LensId::parse("summary").unwrap(),
                target: target.clone(),
            });
            let on = header.lines().find_map(|l| l.strip_prefix("on: ")).unwrap();
            assert_eq!(lens_on(on), Some(target));
        }
        for at in [Stage::Queued, Stage::Sent, Stage::Working] {
            assert_eq!(stage_of(&stage(at)), Some(at));
        }
    }
}
