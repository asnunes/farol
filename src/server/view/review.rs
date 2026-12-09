//! The review as the screen draws it: blocks in the author's order, each file
//! under the one block that reads it, with that block's notes.

use serde::Serialize;

use super::LensView;
use crate::diff::domain::FileChange;
use crate::lenses::application::LensReading;
use crate::lenses::domain::LensTarget;
use crate::map::application::ReviewSnapshot;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ReviewView {
    pub imported_definitions: bool,
    pub branch: String,
    pub base: String,
    pub generated_at: String,
    pub commits_behind: u32,
    pub blocks: Vec<BlockView>,
    /// Files in the diff that no block mentions — only possible when the map is
    /// behind the branch. Shown as a warning, never silently dropped.
    pub unmapped: Vec<String>,
    pub total_files: usize,
    pub viewed_files: usize,
    /// The first file in reading order nobody has read yet, and nothing once
    /// they all have been.
    ///
    /// Answered here because it is a fact about the review — the order the
    /// author arranged and what the reader has got through — and both of those
    /// are already known on this side. Worked out in the browser it was worked
    /// out twice, once to decide where to put the reader when the map arrives
    /// and once to wrap the key that walks to the next unread file, each with
    /// its own idea of what to do when there is none left.
    pub first_unread: Option<String>,
    pub reading_order: Vec<String>,
    /// The pull request's lenses, in order, before the first block.
    pub lenses: Vec<LensView>,
    // Diffs cached for one comparison need a reader-approved refresh when either tree moves.
    pub base_sha: String,
    pub head_sha: String,
    pub progress_revision: String,
}

impl ReviewView {
    /// Shape a snapshot for the wire. The use case gathered the parts; this
    /// only decides how the screen sees them.
    pub fn build(snapshot: &ReviewSnapshot, lenses: &LensReading) -> Self {
        let map = &snapshot.map;
        let scope = &snapshot.scope;
        let progress = &snapshot.progress;
        let commits_behind = snapshot.commits_behind;

        let mut blocks = Vec::new();
        let mut placed: Vec<String> = Vec::new();

        for block in map.blocks() {
            // A block whose every file left the comparison is gone from the
            // screen with them: a band of prose over nothing reads as a bug.
            if !map.paths_in(&block.slug).any(|path| scope.contains(path)) {
                continue;
            }

            let mut files = Vec::new();

            for bf in &block.files {
                let Some(change) = scope.change(&bf.path) else {
                    continue;
                };
                placed.push(bf.path.clone());
                files.push(FileView::build(snapshot, change, lenses));
            }

            let viewed_files = files.iter().filter(|file| file.viewed).count();
            let total_files = files.len();
            blocks.push(BlockView {
                slug: block.slug.to_string(),
                title: block.title.clone(),
                context: block.context.clone(),
                lenses: LensView::all(
                    lenses,
                    snapshot,
                    &LensTarget::Block {
                        slug: block.slug.clone(),
                    },
                ),
                files,
                total_files,
                viewed_files,
            });
        }

        let unmapped: Vec<String> = scope
            .files
            .iter()
            .map(|f| f.path.clone())
            .filter(|p| !placed.contains(p))
            .collect();

        // The order the reader meets the files in: the blocks as the author
        // arranged them. Written once and walked twice, because the count and
        // where to resume are two questions about the same walk.
        let in_reading_order = || blocks.iter().flat_map(|b| b.files.iter());

        let total_files = placed.len();
        let viewed_files = in_reading_order().filter(|f| f.viewed).count();
        let pr_lenses = LensView::all(lenses, snapshot, &LensTarget::Pr);
        let mut places: Vec<(String, bool)> = pr_lenses
            .iter()
            .map(|l| (format!("lens:{}", l.key), l.seen))
            .collect();
        for block in &blocks {
            if block.lenses.is_empty() {
                places.extend(block.files.iter().map(|f| (f.path.clone(), f.viewed)));
            } else {
                places.extend(
                    block
                        .lenses
                        .iter()
                        .map(|l| (format!("lens:{}", l.key), l.seen)),
                );
            }
        }
        let first_unread = places
            .iter()
            .find(|(_, seen)| !seen)
            .map(|(place, _)| place.clone());
        let reading_order = places.into_iter().map(|(place, _)| place).collect();

        ReviewView {
            imported_definitions: lenses.imported,
            branch: scope.branch.clone(),
            base: scope.base_ref.clone(),
            base_sha: scope.base_sha.clone(),
            head_sha: scope.head_sha.clone(),
            progress_revision: crate::server::revision::fingerprint(
                &serde_json::to_vec_pretty(progress).expect("serializable progress"),
            ),
            generated_at: map.generated_at.clone(),
            commits_behind,
            blocks,
            unmapped,
            total_files,
            viewed_files,
            first_unread,
            reading_order,
            lenses: pr_lenses,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct BlockView {
    pub slug: String,
    pub title: String,
    pub context: String,
    /// The block's lenses, in order, between its context and its code.
    pub lenses: Vec<LensView>,
    pub files: Vec<FileView>,
    /// What the block holds, each path once.
    ///
    /// Never zero: a block with no path left in the comparison is not sent.
    pub total_files: usize,
    pub viewed_files: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FileView {
    pub path: String,
    pub status: crate::diff::domain::FileStatus,
    pub additions: u32,
    pub deletions: u32,
    pub viewed: bool,
    /// Read through its block's lenses rather than by a tick of its own, so
    /// there is no tick to take back.
    pub covered: bool,
    /// The note the block wrote for this file.
    pub note: Option<String>,
    pub line_notes: Vec<LineNoteView>,
    /// The file's own lenses, drawn under its header.
    pub lenses: Vec<LensView>,
    pub highlights: Vec<super::ReferenceView>,
    /// Full-file inspection is optional; references carry the relevant excerpts.
    pub folded: bool,
    // A manual tick survives taking back a block lens.
    pub directly_viewed: bool,
    pub content_version: String,
    pub missing_block_lenses: Option<Vec<String>>,
    /// Lens keys whose recorded reading currently covers this file individually.
    pub seen_by_lenses: Vec<String>,
}

impl FileView {
    /// Only ever called with the change git reports for the path. A file the
    /// comparison no longer holds has no status and no line counts to show, and
    /// inventing them is what left merged branches offering diffs the server
    /// then refused.
    fn build(snapshot: &ReviewSnapshot, change: &FileChange, lenses: &LensReading) -> FileView {
        let map = &snapshot.map;
        let progress = &snapshot.progress;
        let path = change.path.as_str();

        let file = map.block_of(path).and_then(|block| block.file(path));
        let note = file.and_then(|f| f.note.clone());
        let mut line_notes: Vec<LineNoteView> = file
            .map(|f| {
                f.line_notes
                    .iter()
                    .map(|n| LineNoteView {
                        from: n.range.from,
                        to: n.range.to,
                        text: n.text.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        line_notes.sort_by_key(|n| (n.from, n.to));

        let missing_block_lenses = lenses.missing_block_lenses(map, progress, change);
        let covered = lenses.covers(map, progress, change);
        let directly_viewed = progress.is_current(path, &change.content_hash);

        let file_lenses = LensView::all(
            lenses,
            snapshot,
            &LensTarget::File {
                path: path.to_string(),
            },
        );
        FileView {
            path: path.to_string(),
            status: change.status,
            additions: change.additions,
            deletions: change.deletions,
            viewed: directly_viewed || covered,
            directly_viewed,
            content_version: change.content_hash.clone(),
            missing_block_lenses,
            seen_by_lenses: lenses.seen_by_lenses(map, progress, change),
            covered,
            note,
            line_notes,
            folded: true,
            lenses: file_lenses,
            highlights: lenses.answers.iter().flat_map(|(answer, freshness)| super::ReferenceView::all(answer, lenses, matches!(freshness, crate::lenses::domain::Freshness::Outdated { changed } if *changed > 0))).filter(|r| r.highlight.is_some() && r.target.path() == path).collect(),
        }
    }
}

/// A note pinned to a span of lines on the new side.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LineNoteView {
    pub from: u32,
    pub to: u32,
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::domain::ReviewScopeSource;
    use crate::map::domain::{LineRange, Position, ReviewMap};
    use crate::progress::domain::Progress;
    use crate::testing::{FakeDiffSource, slug};

    /// Assemble the snapshot the way the use case would, from a fake.
    fn built(map: &ReviewMap, source: FakeDiffSource, progress: &Progress) -> ReviewView {
        let scope = source.scope().unwrap().clone();
        ReviewView::build(
            &ReviewSnapshot {
                map: map.clone(),
                scope,
                progress: progress.clone(),
                commits_behind: 0,
            },
            &crate::lenses::application::LensReading::default(),
        )
    }

    fn map_of(paths: &[(&str, &str)]) -> ReviewMap {
        let mut m = ReviewMap::new("feature/x", "main", "head");
        for (name, _) in paths {
            if m.block(&slug(name)).is_none() {
                m.add_block(&slug(name), "t", "c", Position::End).unwrap();
            }
        }
        for (name, path) in paths {
            m.add_file(&slug(name), *path, None, None).unwrap();
        }
        m
    }

    #[test]
    fn a_mapped_file_the_comparison_no_longer_holds_is_not_offered_at_all() {
        // The base moved under the map — a merge, typically. The map still
        // names the file, git no longer does, and offering it anyway left the
        // pane asking for a diff the server refuses and loading forever.
        let map = map_of(&[("one", "a.rs"), ("one", "gone.rs")]);

        let view = built(
            &map,
            FakeDiffSource::with_paths(&["a.rs"]),
            &Progress::new(),
        );

        let paths: Vec<_> = view.blocks[0].files.iter().map(|f| &f.path).collect();
        assert_eq!(paths, vec!["a.rs"]);
        assert_eq!(view.total_files, 1);
        assert!(view.unmapped.is_empty());
    }

    #[test]
    fn an_empty_comparison_leaves_nothing_on_the_screen_to_read() {
        // Every block went with its files: a band of prose over no diff reads
        // as a bug. The map on disk is untouched — this is the view saying
        // there is nothing here, not the map being repaired.
        let map = map_of(&[("one", "a.rs"), ("two", "b.rs")]);

        let view = built(&map, FakeDiffSource::with_paths(&[]), &Progress::new());

        assert!(view.blocks.is_empty(), "{:?}", view.blocks);
        assert_eq!((view.total_files, view.viewed_files), (0, 0));
    }

    #[test]
    fn where_to_resume_is_the_first_file_in_reading_order_nobody_has_read() {
        // The order the author arranged, not the order git lists paths in.
        let map = map_of(&[("one", "b.rs"), ("one", "a.rs")]);
        let mut progress = Progress::new();
        progress.mark("b.rs", "hash-of-b.rs", "now");

        let view = built(
            &map,
            FakeDiffSource::with_paths(&["a.rs", "b.rs"]),
            &progress,
        );

        assert_eq!(view.first_unread.as_deref(), Some("a.rs"));
    }

    #[test]
    fn a_review_read_to_the_end_has_nowhere_left_to_resume() {
        // Not the first file as a fallback: the key that walks to the next
        // unread file would then jump to the top of a finished review instead
        // of leaving the reader where they are.
        let map = map_of(&[("one", "a.rs")]);
        let mut progress = Progress::new();
        progress.mark("a.rs", "hash-of-a.rs", "now");

        let view = built(&map, FakeDiffSource::with_paths(&["a.rs"]), &progress);

        assert_eq!(view.first_unread, None);
    }

    #[test]
    fn a_file_read_before_it_left_the_comparison_stops_counting_towards_progress() {
        // Otherwise the bar reads 2 / 1 once half the scope goes away.
        let map = map_of(&[("one", "a.rs"), ("one", "gone.rs")]);
        let mut progress = Progress::new();
        progress.mark("a.rs", "hash-of-a.rs", "now");
        progress.mark("gone.rs", "hash-of-gone.rs", "now");

        let view = built(&map, FakeDiffSource::with_paths(&["a.rs"]), &progress);

        assert_eq!((view.total_files, view.viewed_files), (1, 1));
    }

    #[test]
    fn files_the_map_never_mentions_are_reported_not_hidden() {
        let map = map_of(&[("one", "a.rs")]);
        let source = FakeDiffSource::with_paths(&["a.rs", "arrived_later.rs"]);
        let view = built(&map, source, &Progress::new());
        assert_eq!(view.unmapped, vec!["arrived_later.rs"]);
    }

    #[test]
    fn viewed_count_reflects_progress() {
        let map = map_of(&[("one", "a.rs"), ("one", "b.rs")]);
        let source = FakeDiffSource::with_paths(&["a.rs", "b.rs"]);
        let mut progress = Progress::new();
        progress.mark("a.rs", "hash-of-a.rs", "now");

        let view = built(&map, source, &progress);
        assert_eq!(view.total_files, 2);
        assert_eq!(view.viewed_files, 1);
    }

    #[test]
    fn a_file_that_changed_under_the_mark_comes_back_unread() {
        // The whole point of anchoring progress to the content: a rebase that
        // only moves the file leaves the mark alone, and a real change takes it
        // off. Comparing paths alone left every file struck through for good,
        // and this test passed anyway because it marked a hash that matched
        // nothing.
        let map = map_of(&[("one", "a.rs")]);
        let source = FakeDiffSource::with_paths(&["a.rs"]);
        let mut progress = Progress::new();
        progress.mark("a.rs", "the-hash-it-had-before-the-fix", "now");

        let view = built(&map, source, &progress);

        assert_eq!(view.viewed_files, 0);
        assert!(!view.blocks[0].files[0].viewed);
    }

    #[test]
    fn line_notes_arrive_in_the_order_the_reader_meets_them() {
        // They are written in whatever order the session thought of them; the
        // screen shows them going down the file.
        let mut map = map_of(&[("first", "a.rs")]);
        for (from, to, text) in [(40, 42, "later"), (10, 12, "earlier")] {
            map.add_line_note(
                &slug("first"),
                "a.rs",
                LineRange::new(from, to).unwrap(),
                text,
            )
            .unwrap();
        }

        let view = built(
            &map,
            FakeDiffSource::with_paths(&["a.rs"]),
            &Progress::new(),
        );

        let file = view.blocks[0]
            .files
            .iter()
            .find(|f| f.path == "a.rs")
            .unwrap();
        let spans: Vec<_> = file.line_notes.iter().map(|n| (n.from, n.to)).collect();
        assert_eq!(spans, vec![(10, 12), (40, 42)]);
    }

    #[test]
    fn files_remain_optional_with_their_lenses_available() {
        use crate::lenses::application::LensReading;
        use crate::lenses::domain::{
            Covered, Freshness, LensAnswer, LensCatalog, LensId, LensTarget,
        };
        let map = map_of(&[("core", "a.rs"), ("core", "b.rs"), ("core", "c.rs")]);
        let source = FakeDiffSource::with_paths(&["a.rs", "b.rs", "c.rs"]);
        let scope = source.scope().unwrap().clone();
        let blob = |p: &str| scope.change(p).unwrap().content_hash.clone();
        let tests = LensAnswer {
            lens: LensId::parse("tests").unwrap(),
            target: LensTarget::File {
                path: "a.rs".into(),
            },
            text: "- retries `a.rs:3`".into(),
            written_at: "abc1234".into(),
            covers: vec![Covered {
                path: "a.rs".into(),
                blob: blob("a.rs"),
            }],
            prompt_hash: "p".into(),
            references: vec![],
            highlights: vec![],
            represented_paths: Default::default(),
            reference_evidence: vec![],
        };
        let smell = LensAnswer {
            lens: LensId::parse("smell").unwrap(),
            target: LensTarget::File {
                path: "c.rs".into(),
            },
            text: "- duplicated rule".into(),

            covers: vec![Covered {
                path: "c.rs".into(),
                blob: blob("c.rs"),
            }],
            ..tests.clone()
        };
        let reading = LensReading {
            imported: false,
            highlights: vec![],
            lenses: LensCatalog::default().enabled(),
            answers: vec![(tests, Freshness::Written), (smell, Freshness::Written)],
        };

        let view = ReviewView::build(
            &ReviewSnapshot {
                map,
                scope,
                progress: Progress::new(),
                commits_behind: 0,
            },
            &reading,
        );

        let files = &view.blocks[0].files;
        assert!(
            files[0].folded,
            "once lenses are written a file is not shown until it is opened"
        );
        assert!(
            files[1].folded && files[2].folded,
            "file inspection is optional"
        );
        assert_eq!(files[0].lenses[0].title, "Tests");
        let pr: Vec<_> = view
            .lenses
            .iter()
            .map(|l| (l.id.as_str(), l.state))
            .collect();
        assert_eq!(
            pr,
            vec![
                ("overview", super::super::LensState::Missing),
                ("risk", super::super::LensState::Missing),
                ("evidence", super::super::LensState::Missing)
            ],
            "the pull request's lenses are drawn, written or not"
        );
    }
}
