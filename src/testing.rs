//! Stand-ins for the ports, so behaviour can be driven without a repository on
//! disk.
//!
//! This is what the injection buys: derivation, re-anchoring and the view rules
//! are exercised against hand-built diffs, where a case that would take three
//! commits to set up is four lines instead.

use std::sync::{Arc, Mutex};

use crate::agent::domain::{
    AgentAddress, AgentDomain, Harness, ModelOptions, Provider, ProviderDirectory, ProviderId,
    ProviderTurn, Recipient, RecipientOption, SelectedProvider,
};
use crate::review_sessions::domain::{OpenRequest, ReviewHost, ReviewInfo, ReviewRegistry};

use crate::diff::domain::{
    CommitHistorySource, FileChange, FileDiff, FileDiffSource, FileStatus, Hunk, Line, LineKind,
    ReviewScopeSource, Scope,
};
use crate::error::Result;
use crate::map::domain::{MapRepository, ReviewMap, Slug};
use crate::progress::domain::{Progress, ProgressRepository};

/// A diff source you assemble by hand.
pub struct FakeDiffSource {
    head_reads: Mutex<std::collections::VecDeque<Result<crate::diff::domain::HeadState>>>,
    scope: Scope,
    /// (from, to, path) -> the diff between those two commits.
    between: Vec<((String, String, String), FileDiff)>,
    line_counts: Vec<(String, u32)>,
    /// path -> the hunks its diff prints, when a test cares which.
    shown: Vec<(String, Vec<Hunk>)>,
    ancestors: Vec<String>,
    distances: Vec<(String, u32)>,
    uncommitted: bool,
}

impl FakeDiffSource {
    pub fn with_head_reads(self, reads: Vec<Result<crate::diff::domain::HeadState>>) -> Self {
        *self.head_reads.lock().unwrap() = reads.into();
        self
    }

    pub fn with_paths(paths: &[&str]) -> Self {
        Self {
            head_reads: Mutex::new(Default::default()),
            scope: Scope {
                branch: "feature/x".into(),
                base_ref: "main".into(),
                head_ref: "feature/x".into(),
                base_sha: "base".into(),
                head_sha: "head".into(),
                merge_base: true,
                files: paths.iter().map(|p| change(p)).collect(),
            },
            between: Vec::new(),
            line_counts: Vec::new(),
            shown: Vec::new(),
            ancestors: Vec::new(),
            distances: Vec::new(),
            uncommitted: false,
        }
    }

    /// Declare how a file changed between two commits, which is what
    /// re-anchoring reads.
    pub fn changed_between(mut self, from: &str, to: &str, path: &str, hunks: Vec<Hunk>) -> Self {
        self.between.push((
            (from.into(), to.into(), path.into()),
            FileDiff {
                path: path.into(),
                old_path: None,
                status: FileStatus::Modified,
                hunks,
                binary: false,
                additions: 0,
                deletions: 0,
                line_count: 0,
                new_content_hash: format!("hash-of-{path}-at-{to}"),
            },
        ));
        self
    }

    /// A commit this history has: the two ends of the review, and every one a
    /// test declared as an ancestor, a distance or one side of a diff.
    fn knows(&self, sha: &str) -> bool {
        sha == self.scope.head_sha
            || sha == self.scope.base_sha
            || self.ancestors.iter().any(|s| s == sha)
            || self.distances.iter().any(|(s, _)| s == sha)
            || self
                .between
                .iter()
                .any(|((f, t, _), _)| f == sha || t == sha)
    }

    /// The paths under review, for a fake host that has to know which files
    /// its pull request holds.
    pub fn paths(&self) -> Vec<String> {
        self.scope.files.iter().map(|f| f.path.clone()).collect()
    }

    /// As if the checkout had changes no commit holds yet.
    pub fn dirty(mut self) -> Self {
        self.uncommitted = true;
        self
    }

    /// Declare which hunks the file's diff prints, for a test about what the
    /// diff reaches rather than about what the file contains.
    pub fn showing(mut self, path: &str, hunks: Vec<Hunk>) -> Self {
        self.shown.push((path.into(), hunks));
        self
    }

    pub fn with_line_count(mut self, path: &str, lines: u32) -> Self {
        self.line_counts.push((path.into(), lines));
        self
    }

    pub fn with_ancestors(mut self, shas: &[&str]) -> Self {
        self.ancestors = shas.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn at_distance(mut self, sha: &str, commits: u32) -> Self {
        self.distances.push((sha.into(), commits));
        self
    }

    /// The commit the review is measured from. What an export is matched by.
    pub fn from_base(mut self, sha: &str) -> Self {
        self.scope.base_sha = sha.into();
        self
    }

    pub fn on_commit(mut self, sha: &str) -> Self {
        self.scope.head_sha = sha.into();
        self
    }
}

fn change(path: &str) -> FileChange {
    FileChange {
        path: path.to_string(),
        old_path: None,
        status: FileStatus::Modified,
        additions: 3,
        deletions: 1,
        // The same identity `content_hash` hands out, so a fake scope and a
        // fake mark of `read` agree with each other.
        content_hash: format!("hash-of-{path}"),
    }
}

impl FakeDiffSource {
    /// What the file's diff prints. Undeclared, it prints the whole file —
    /// generous like `file_line_count` is, so a test only says where the diff
    /// reaches when that is the thing under test.
    fn hunks_of(&self, path: &str) -> Result<Vec<Hunk>> {
        if let Some((_, hunks)) = self.shown.iter().find(|(p, _)| p == path) {
            return Ok(hunks.clone());
        }
        let lines = self.file_line_count(path)?;
        Ok(vec![Hunk {
            old_start: 1,
            old_lines: lines,
            new_start: 1,
            new_lines: lines,
            lines: vec![],
        }])
    }
}

impl ReviewScopeSource for FakeDiffSource {
    fn scope(&self) -> Result<&Scope> {
        Ok(&self.scope)
    }

    fn file_line_count(&self, path: &str) -> Result<u32> {
        if !self.scope.contains(path) {
            return Err(self.scope.reject(path).into());
        }
        // Generous by default so a test only declares a size when the size is
        // the thing under test.
        Ok(self
            .line_counts
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, n)| *n)
            .unwrap_or(10_000))
    }

    /// The line at `n` says which line it is, so a test that opens a range can
    /// assert it got that range and not one beside it.
    fn file_lines(&self, path: &str, from: u32, to: u32) -> Result<Vec<String>> {
        let count = self.file_line_count(path)?;
        let last = to.min(count);
        Ok((from.max(1)..=last).map(|n| format!("line {n}")).collect())
    }
}

impl FileDiffSource for FakeDiffSource {
    fn side_hash(&self, path: &str, side: crate::diff::domain::Side) -> Result<Option<String>> {
        let hash = self.content_hash(path)?;
        Ok(Some(if side == crate::diff::domain::Side::Old {
            format!("old-{hash}")
        } else {
            hash
        }))
    }

    fn file_diff(&self, path: &str) -> Result<FileDiff> {
        // The real source refuses a path outside the window; a fake that did
        // not would let tests pass over behaviour that does not exist.
        if !self.scope.contains(path) {
            return Err(self.scope.reject(path).into());
        }
        Ok(FileDiff {
            path: path.to_string(),
            old_path: None,
            status: FileStatus::Modified,
            hunks: self.hunks_of(path)?,
            binary: false,
            line_count: self.file_line_count(path)?,
            additions: 3,
            deletions: 1,
            new_content_hash: format!("hash-of-{path}"),
        })
    }

    fn content_hash(&self, path: &str) -> Result<String> {
        // The real source refuses a path outside the window; so does this.
        if !self.scope.contains(path) {
            return Err(self.scope.reject(path).into());
        }
        Ok(format!("hash-of-{path}"))
    }

    fn file_diff_between(&self, from: &str, to: &str, path: &str) -> Result<Option<FileDiff>> {
        // git cannot diff from a commit it does not have, and says so. Calling
        // that "identical" is what once hid a derive that failed for real.
        for sha in [from, to] {
            if !self.knows(sha) {
                return Err(crate::error::Error::msg(format!("cannot resolve '{sha}'")));
            }
        }
        Ok(self
            .between
            .iter()
            .find(|((f, t, p), _)| f == from && t == to && p == path)
            .map(|(_, diff)| diff.clone()))
    }
}

impl CommitHistorySource for FakeDiffSource {
    fn head_sha(&self) -> Result<String> {
        Ok(self.scope.head_sha.clone())
    }

    fn commits_ahead_of(&self, sha: &str) -> Result<u32> {
        Ok(self
            .distances
            .iter()
            .find(|(s, _)| s == sha)
            .map(|(_, n)| *n)
            .unwrap_or(0))
    }

    fn is_ancestor(&self, sha: &str) -> Result<bool> {
        Ok(self.ancestors.iter().any(|s| s == sha))
    }

    fn uncommitted(&self) -> Result<bool> {
        Ok(self.uncommitted)
    }
}

/// Map storage that never touches the filesystem.
#[derive(Default)]
pub struct InMemoryMapRepository {
    maps: Mutex<Vec<ReviewMap>>,
}

impl InMemoryMapRepository {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn seed(&self, map: ReviewMap) {
        self.maps.lock().unwrap().push(map);
    }
}

impl MapRepository for InMemoryMapRepository {
    fn load_at(&self, sha: &str) -> Result<Option<ReviewMap>> {
        Ok(self
            .maps
            .lock()
            .unwrap()
            .iter()
            .find(|m| m.generated_at == sha)
            .cloned())
    }

    fn stored_shas(&self) -> Result<Vec<String>> {
        Ok(self
            .maps
            .lock()
            .unwrap()
            .iter()
            .map(|m| m.generated_at.clone())
            .collect())
    }

    fn save(&self, map: &ReviewMap) -> Result<()> {
        let mut maps = self.maps.lock().unwrap();
        maps.retain(|m| m.generated_at != map.generated_at);
        maps.push(map.clone());
        Ok(())
    }

    fn delete(&self, sha: &str) -> Result<()> {
        self.maps.lock().unwrap().retain(|m| m.generated_at != sha);
        Ok(())
    }
}

/// Storage that refuses to answer, for the paths that only run when something
/// underneath has broken.
#[derive(Default)]
pub struct BrokenProgressRepository;

impl ProgressRepository for BrokenProgressRepository {
    fn load(&self) -> Result<Progress> {
        Err(crate::error::Error::msg("the store is unreadable"))
    }

    fn save(&self, _progress: &Progress) -> Result<()> {
        Err(crate::error::Error::msg("the store is unwritable"))
    }
}

#[derive(Default)]
pub struct InMemoryProgressRepository {
    progress: Mutex<Progress>,
    /// A store that cannot be read, for the tests about what happens to work
    /// that depends on knowing what was read.
    broken: bool,
}

impl InMemoryProgressRepository {
    pub fn broken() -> Self {
        Self {
            broken: true,
            ..Default::default()
        }
    }
}

impl ProgressRepository for InMemoryProgressRepository {
    fn load(&self) -> Result<Progress> {
        if self.broken {
            return Err(crate::error::Error::msg("progress file is not readable"));
        }
        Ok(self.progress.lock().unwrap().clone())
    }

    fn save(&self, progress: &Progress) -> Result<()> {
        *self.progress.lock().unwrap() = progress.clone();
        Ok(())
    }
}

/// A hunk with only the counts filled in — enough for range arithmetic.
pub fn hunk(old_start: u32, old_lines: u32, new_lines: u32) -> Hunk {
    Hunk {
        old_start,
        old_lines,
        new_start: old_start,
        new_lines,
        lines: vec![],
    }
}

/// A hunk that also carries line bodies, so snapshots have something to quote.
pub fn hunk_with_lines(old_start: u32, contents: &[&str]) -> Hunk {
    Hunk {
        old_start,
        old_lines: contents.len() as u32,
        new_start: old_start,
        new_lines: contents.len() as u32,
        lines: contents
            .iter()
            .enumerate()
            .map(|(i, c)| Line {
                kind: LineKind::Removed,
                old_number: Some(old_start + i as u32),
                new_number: None,
                content: c.to_string(),
            })
            .collect(),
    }
}

/// A slug from a literal. Tests state the shape they mean; a malformed one is a
/// bug in the test, not a case under test.
pub fn slug(s: &str) -> Slug {
    Slug::parse(s).expect("test slugs must be well formed")
}

/// The map services over fakes, assembled the way the composition root does.
///
/// Returned together because a test that writes usually also reads back, and
/// splitting the call would make every test build both by hand.
pub struct MapServices {
    pub versions: crate::map::application::MapVersions,
    pub derivation: crate::map::application::MapDerivation,
    pub editor: crate::map::application::MapEditor,
}

pub fn services(source: FakeDiffSource, repo: Arc<InMemoryMapRepository>) -> MapServices {
    use crate::diff::application::{CommitHistory, FileDiffs, ReviewScope};
    use crate::map::application::{MapDerivation, MapEditor, MapReconciler, MapVersions};

    let source = Arc::new(source);
    let scope = ReviewScope::new(source.clone());
    let reconciler = MapReconciler::new(scope.clone(), FileDiffs::new(source.clone()));
    let versions = MapVersions::new(scope.clone(), CommitHistory::new(source), repo.clone());
    let derivation = MapDerivation::new(versions.clone(), scope, reconciler, repo.clone());

    MapServices {
        editor: MapEditor::new(derivation.clone(), versions.clone(), repo),
        versions,
        derivation,
    }
}

/// Threads over a real store in a folder that goes away with the test.
///
/// The real one rather than a stand-in: a folder of markdown files is
/// microseconds to write and it puts the header parser in the path, which
/// is the fragile part. The directory comes back with it because it has to
/// outlive what is built on top of it.
pub fn thread_store(paths: &[&str]) -> (tempfile::TempDir, crate::comments::application::Comments) {
    let dir = tempfile::tempdir().unwrap();
    let comments = comments_at(
        dir.path(),
        Arc::new(FakeDiffSource::with_paths(paths)),
        Arc::new(crate::comments::infra::SystemClock),
    );
    (dir, comments)
}

/// Threads over a store in `dir`, reading this source and stamped by this
/// clock: the one assembly every test of threads goes through, so a new
/// collaborator of `Comments` is added here and nowhere else.
pub fn comments_at(
    dir: &std::path::Path,
    source: Arc<FakeDiffSource>,
    clock: Arc<dyn crate::comments::domain::Clock>,
) -> crate::comments::application::Comments {
    use crate::diff::application::{FileDiffs, ReviewScope};

    let store = crate::shared::paths::Store::new(dir, "feature/x");
    let scope = ReviewScope::new(source.clone());
    crate::comments::application::Comments::new(
        Arc::new(crate::comments::infra::MarkdownComments::new(&store, dir)),
        crate::map::application::GetScope::new(scope.clone()),
        crate::comments::application::CommentReach::new(scope, FileDiffs::new(source)),
        clock,
    )
}

/// Everything a server holds, over the fakes: what the tests of the server
/// reach for when what they are about is not the use cases themselves.
///
/// Built by the program's own assembly over fake ports, so a test exercises
/// the server wired exactly as a reviewer runs it.
pub fn server_use_cases() -> (tempfile::TempDir, crate::server::ServerUseCases) {
    let (dir, ports) = fake_ports(&["a.rs", "b.rs", "Cargo.lock"]);
    (dir, serve(&ports))
}

/// The server's use cases over these ports, with no agent and preferences in
/// memory.
pub fn serve(ports: &crate::cmd::Ports) -> crate::server::ServerUseCases {
    crate::cmd::server_use_cases(
        ports,
        crate::cmd::Serving {
            agents: crate::cmd::test_agent_work(
                None,
                std::path::Path::new("/nonexistent"),
                Default::default(),
            ),
            config: Arc::new(InMemoryConfigRepository::default()),
        },
    )
}

/// Every port over a fake or an in-memory store, for a review of `paths`. A
/// test that needs one of them different swaps that field. Threads go to a
/// real folder of markdown files, which comes back with them because it has to
/// outlive what is built on top.
pub fn fake_ports(paths: &[&str]) -> (tempfile::TempDir, crate::cmd::Ports) {
    let dir = tempfile::tempdir().unwrap();
    let store = crate::shared::paths::Store::new(dir.path(), "feature/x");
    let source = Arc::new(FakeDiffSource::with_paths(paths));
    let unhosted = Arc::new(crate::comments::infra::Unhosted);
    let ports = crate::cmd::Ports {
        scope: source.clone(),
        diffs: source.clone(),
        history: source,
        comments: Arc::new(crate::comments::infra::MarkdownComments::new(
            &store,
            dir.path(),
        )),
        maps: Arc::new(InMemoryMapRepository::new()),
        progress: Arc::new(InMemoryProgressRepository::default()),
        lens_catalog: Arc::new(InMemoryLensCatalog::default()),
        lens_answers: Arc::new(InMemoryLensAnswers::default()),
        review_definitions: Arc::new(InMemoryReviewDefinitions::default()),
        modes: Arc::new(InMemoryModeStore::default()),
        drafts: Arc::new(InMemoryPullDrafts::default()),
        pulls: unhosted.clone(),
        pending: unhosted.clone(),
        marks: unhosted,
        pusher: Arc::new(RecordingPusher::default()),
        clock: Arc::new(crate::comments::infra::SystemClock),
        host: None,
    };
    (dir, ports)
}

/// The editor alone, for the many tests that only write.
pub fn editor(
    source: FakeDiffSource,
    repo: Arc<InMemoryMapRepository>,
) -> crate::map::application::MapEditor {
    services(source, repo).editor
}

/// The reconciler over fakes, for exercising note movement directly instead of
/// through a derivation.
pub fn reconciler(source: FakeDiffSource) -> crate::map::application::MapReconciler {
    use crate::diff::application::{FileDiffs, ReviewScope};
    let source = Arc::new(source);
    crate::map::application::MapReconciler::new(
        ReviewScope::new(source.clone()),
        FileDiffs::new(source),
    )
}

/// A map holding one empty block per slug, in the order given.
///
/// The fixture the map's own tests are written against: five of them had
/// written it out, identically, before it moved here.
pub fn map_with(slugs: &[&str]) -> crate::map::domain::ReviewMap {
    use crate::map::domain::{Position, ReviewMap};
    let mut map = ReviewMap::new("feature/x", "main", "abc123");
    for s in slugs {
        map.add_block(&slug(s), "t", "c", Position::End).unwrap();
    }
    map
}

/// A map with one block, one file and one note on it.
pub fn map_with_note(
    sha: &str,
    range: crate::map::domain::LineRange,
    text: &str,
) -> crate::map::domain::ReviewMap {
    use crate::map::domain::{Position, ReviewMap};
    let mut map = ReviewMap::new("feature/x", "main", sha);
    map.add_block(&slug("core"), "Core", "why", Position::End)
        .unwrap();
    map.add_file(&slug("core"), "a.rs", None, None).unwrap();
    map.add_line_note(&slug("core"), "a.rs", range, text)
        .unwrap();
    map
}

/// A map service and a scope over the same fake, for exercising a use case the
/// way `wiring` assembles it.
pub fn use_case_setup(paths: &[&str]) -> (MapServices, crate::diff::application::ReviewScope) {
    // A declared size, so a range check has something definite to fail against.
    let fake = || {
        paths
            .iter()
            .fold(FakeDiffSource::with_paths(paths), |f, p| {
                f.with_line_count(p, 100)
            })
    };
    let scope = crate::diff::application::ReviewScope::new(Arc::new(fake()));
    (
        services(fake(), Arc::new(InMemoryMapRepository::new())),
        scope,
    )
}

/// A block called `core` holding the given paths, which is the arrangement
/// almost every use-case test needs before it can do anything interesting.
pub fn with_block(paths: &[&str]) -> (MapServices, crate::diff::application::ReviewScope) {
    let (svc, scope) = use_case_setup(paths);
    let resolved = scope
        .paths(&paths.iter().map(|p| p.to_string()).collect::<Vec<_>>())
        .expect("the fake serves every path it was given");
    crate::map::application::AddBlock::new(svc.editor.clone())
        .execute(
            &slug("core"),
            "t",
            "c",
            crate::map::domain::Position::End,
            &resolved,
        )
        .expect("opening the first block cannot fail");
    (svc, scope)
}

pub fn range(from: u32, to: u32) -> crate::map::domain::LineRange {
    crate::map::domain::LineRange::new(from, to).expect("test ranges must be well formed")
}

/// Paths in `core`, in reading order.
pub fn block_paths(map: &crate::map::domain::ReviewMap) -> Vec<String> {
    map.block(&slug("core"))
        .expect("the core block should be there")
        .files
        .iter()
        .map(|f| f.path.clone())
        .collect()
}

/// Line notes on `core`'s first file, in the order they will be read.
pub fn line_notes(
    map: &crate::map::domain::ReviewMap,
) -> Vec<(crate::map::domain::LineRange, String)> {
    map.block(&slug("core"))
        .expect("the core block should be there")
        .files
        .first()
        .map(|f| {
            f.line_notes
                .iter()
                .map(|n| (n.range, n.text.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// The state a derivation leaves behind when a note's code was rewritten.
///
/// Goes through the same path a real derivation takes — write the note, then
/// let the map deactivate it — rather than reaching into the map, which is no
/// longer possible and was never a fair setup.
pub fn orphaned(
    editor: &crate::map::application::MapEditor,
    old: crate::map::domain::LineRange,
    text: &str,
) {
    use crate::map::domain::{MapError, NoteFate, OrphanReason};

    editor
        .edit(|map| {
            map.add_line_note(&slug("core"), "a.rs", old, text)?;
            map.reanchor_notes(|_, note| {
                Ok::<_, MapError>(if note.range == old {
                    NoteFate::Orphan {
                        snapshot: "the code it covered".into(),
                        reason: OrphanReason::HunkOverlap,
                    }
                } else {
                    NoteFate::Keep
                })
            })
        })
        .expect("seeding an orphan cannot fail");
}

/// A publisher that keeps what it was handed instead of sending it.
///
/// The pending review lives here as GitHub would keep it: comments by id, each
/// pending until a review is submitted. That is how a test asserts what is on
/// the pull request without a network, and how the order of a replace — add
/// the new one, then take the old one back — can be seen at all.
pub struct FakePublisher {
    readiness: crate::comments::domain::Readiness,
    sent: Mutex<Option<crate::comments::domain::Review>>,
    remote: Mutex<Vec<(String, crate::comments::domain::RemoteState)>>,
    /// Every call that changed the pending review, in order: `add <id>`,
    /// `edit <id>`, `remove <id>`.
    calls: Mutex<Vec<String>>,
    marked: Mutex<Vec<String>>,
    /// What `mark_read` answers. `Err` is the case that matters: the review is
    /// already on the pull request when it happens.
    marking: Mutex<Option<String>>,
    /// What `add_pending` answers instead of adding.
    adding: Mutex<Option<String>>,
    /// The lines each comment is on, for `pending_comments`.
    lines: Mutex<Vec<(String, crate::comments::domain::Lines)>>,
    /// The files the pull request holds, when a test says. Marking a file it
    /// does not hold is not taken, as on GitHub.
    pr_files: Mutex<Option<Vec<String>>>,
    /// How many comments were ever added, which is what names the next one.
    /// Never the size of what is held: that shrinks on a removal, and the
    /// next id would then repeat one still there, which GitHub never does.
    added: Mutex<usize>,
}

impl FakePublisher {
    pub fn ready_at(head: &str) -> Self {
        Self::blocked(crate::comments::domain::Readiness::Ready {
            pull_request: 12,
            id: "PR_kwDO".into(),
            mine: false,
            head: head.into(),
            author: "alice".into(),
            url: "https://example.test/pull/12".into(),
        })
    }

    pub fn blocked(readiness: crate::comments::domain::Readiness) -> Self {
        Self {
            readiness,
            sent: Mutex::new(None),
            remote: Mutex::new(Vec::new()),
            calls: Mutex::new(Vec::new()),
            marked: Mutex::new(Vec::new()),
            marking: Mutex::new(None),
            adding: Mutex::new(None),
            lines: Mutex::new(Vec::new()),
            added: Mutex::new(0),
            pr_files: Mutex::new(None),
        }
    }

    /// The pull request belongs to whoever is reviewing it, which is the one
    /// arrangement where approving is not on the table.
    pub fn mine(mut self) -> Self {
        if let crate::comments::domain::Readiness::Ready { mine, .. } = &mut self.readiness {
            *mine = true;
        }
        self
    }

    /// A host that takes the review and then refuses to mark anything.
    pub fn marking_fails(self, why: &str) -> Self {
        *self.marking.lock().unwrap() = Some(why.into());
        self
    }

    /// The files the pull request holds; a mark on any other is not taken.
    pub fn holding_files(self, paths: Vec<String>) -> Self {
        *self.pr_files.lock().unwrap() = Some(paths);
        self
    }

    /// The paths of `paths` the pull request holds, and the refusal GitHub
    /// gives when it holds none of them.
    fn takes(&self, paths: &[String]) -> Result<Vec<String>> {
        if let Some(why) = self.marking.lock().unwrap().clone() {
            return Err(crate::comments::domain::CommentError::Refused { what: why }.into());
        }
        let taken: Vec<String> = match &*self.pr_files.lock().unwrap() {
            Some(held) => paths.iter().filter(|p| held.contains(p)).cloned().collect(),
            None => paths.to_vec(),
        };
        if taken.is_empty() && !paths.is_empty() {
            return Err(crate::comments::domain::CommentError::Refused {
                what: "no such file in the pull request".into(),
            }
            .into());
        }
        Ok(taken)
    }

    /// Files already marked as read on the pull request.
    pub fn viewing(self, paths: &[&str]) -> Self {
        self.marked
            .lock()
            .unwrap()
            .extend(paths.iter().map(|p| p.to_string()));
        self
    }

    /// A host that refuses every new pending comment.
    pub fn adding_fails(self, why: &str) -> Self {
        *self.adding.lock().unwrap() = Some(why.into());
        self
    }

    pub fn marked(&self) -> Vec<String> {
        self.marked.lock().unwrap().clone()
    }

    pub fn sent(&self) -> crate::comments::domain::Review {
        self.sent.lock().unwrap().clone().expect("nothing was sent")
    }

    pub fn nothing_sent(&self) -> bool {
        self.sent.lock().unwrap().is_none()
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    /// What the pull request holds under an id, as `remote` would answer.
    pub fn state_of(&self, id: &str) -> crate::comments::domain::RemoteState {
        self.remote
            .lock()
            .unwrap()
            .iter()
            .find(|(known, _)| known == id)
            .map(|(_, state)| state.clone())
            .unwrap_or(crate::comments::domain::RemoteState::Gone)
    }

    /// A pending comment written on the pull request's page, on these lines.
    pub fn pending_at(self, id: &str, at: crate::comments::domain::Lines, body: &str) -> Self {
        self.lines.lock().unwrap().push((id.into(), at));
        self.holding(
            id,
            crate::comments::domain::RemoteState::Pending { body: body.into() },
        )
    }

    /// Put something on the pull request as if it had been written there.
    pub fn holding(self, id: &str, state: crate::comments::domain::RemoteState) -> Self {
        self.remote.lock().unwrap().push((id.into(), state));
        self
    }
}

impl crate::comments::domain::PullRequests for FakePublisher {
    fn readiness(&self, _branch: &str, _head: &str) -> Result<crate::comments::domain::Readiness> {
        Ok(self.readiness.clone())
    }

    fn open_pull(
        &self,
        base: &str,
        branch: &str,
        draft: &crate::comments::domain::PullDraft,
    ) -> Result<crate::comments::domain::OpenedPull> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("open {branch} into {base}: {}", draft.title));
        Ok(crate::comments::domain::OpenedPull {
            number: 13,
            url: "https://example.test/pull/13".into(),
        })
    }
}

impl crate::comments::domain::PendingReview for FakePublisher {
    fn add_pending(
        &self,
        _pull: &str,
        _head: &str,
        at: &crate::comments::domain::Lines,
        body: &str,
    ) -> Result<String> {
        if let Some(why) = self.adding.lock().unwrap().clone() {
            return Err(crate::comments::domain::CommentError::Refused { what: why }.into());
        }
        let mut remote = self.remote.lock().unwrap();
        let mut added = self.added.lock().unwrap();
        *added += 1;
        let id = format!("PRRC_{added}");
        self.lines.lock().unwrap().push((id.clone(), at.clone()));
        remote.push((
            id.clone(),
            crate::comments::domain::RemoteState::Pending { body: body.into() },
        ));
        self.calls.lock().unwrap().push(format!("add {id}"));
        Ok(id)
    }

    /// Like GitHub: a comment that is not there is refused, and one already
    /// submitted takes the new words and stays submitted.
    fn edit_pending(&self, id: &str, body: &str) -> Result<()> {
        use crate::comments::domain::RemoteState;
        let mut remote = self.remote.lock().unwrap();
        let Some((_, state)) = remote.iter_mut().find(|(known, _)| known == id) else {
            return Err(crate::comments::domain::CommentError::Refused {
                what: format!("Could not resolve to a node with the global id of '{id}'"),
            }
            .into());
        };
        *state = match state {
            RemoteState::Published { url, .. } => RemoteState::Published {
                body: body.into(),
                url: url.clone(),
            },
            _ => RemoteState::Pending { body: body.into() },
        };
        self.calls.lock().unwrap().push(format!("edit {id}"));
        Ok(())
    }

    fn remove_pending(&self, id: &str) -> Result<()> {
        self.remote.lock().unwrap().retain(|(known, _)| known != id);
        self.calls.lock().unwrap().push(format!("remove {id}"));
        Ok(())
    }

    fn remote(&self, ids: &[String]) -> Result<Vec<crate::comments::domain::RemoteComment>> {
        Ok(ids
            .iter()
            .map(|id| crate::comments::domain::RemoteComment {
                id: id.clone(),
                state: self.state_of(id),
            })
            .collect())
    }

    fn pending_comments(
        &self,
        _pull: &str,
    ) -> Result<Vec<crate::comments::domain::PendingComment>> {
        let lines = self.lines.lock().unwrap();
        Ok(self
            .remote
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(id, state)| match state {
                crate::comments::domain::RemoteState::Pending { body } => {
                    let (_, at) = lines.iter().find(|(known, _)| known == id)?;
                    Some(crate::comments::domain::PendingComment {
                        id: id.clone(),
                        body: body.clone(),
                        at: crate::comments::domain::PendingAt::Lines(at.clone()),
                    })
                }
                _ => None,
            })
            .collect())
    }

    fn submit(&self, review: &crate::comments::domain::Review) -> Result<String> {
        *self.sent.lock().unwrap() = Some(review.clone());
        for (id, state) in self.remote.lock().unwrap().iter_mut() {
            if let crate::comments::domain::RemoteState::Pending { body } = state {
                *state = crate::comments::domain::RemoteState::Published {
                    body: body.clone(),
                    url: format!("https://example.test/r1#{id}"),
                };
            }
        }
        Ok("https://example.test/r1".into())
    }
}

impl crate::comments::domain::ReadMarks for FakePublisher {
    fn mark_read(&self, _pull: &str, paths: &[String]) -> Result<usize> {
        let taken = self.takes(paths)?;
        let mut marked = self.marked.lock().unwrap();
        for path in &taken {
            if !marked.contains(path) {
                marked.push(path.clone());
            }
        }
        Ok(taken.len())
    }

    fn mark_unread(&self, _pull: &str, paths: &[String]) -> Result<usize> {
        let taken = self.takes(paths)?;
        self.marked
            .lock()
            .unwrap()
            .retain(|path| !taken.contains(path));
        self.calls
            .lock()
            .unwrap()
            .push(format!("unmark {}", taken.join(", ")));
        Ok(taken.len())
    }

    fn files(&self, _pull: &str) -> Result<Vec<crate::comments::domain::PullFile>> {
        let marked = self.marked();
        // The files the pull request holds when a test says, and otherwise
        // only the marked ones, which is all the fake can know of.
        let held = self
            .pr_files
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| marked.clone());
        Ok(held
            .into_iter()
            .map(|path| crate::comments::domain::PullFile {
                viewed: marked.contains(&path),
                path,
            })
            .collect())
    }
}

/// A pull request draft, remembered in memory.
#[derive(Default)]
pub struct InMemoryPullDrafts(Mutex<Option<crate::comments::domain::PullDraft>>);

impl crate::comments::domain::PullDraftStore for InMemoryPullDrafts {
    fn read(&self) -> Result<Option<crate::comments::domain::PullDraft>> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn write(&self, draft: &crate::comments::domain::PullDraft) -> Result<()> {
        *self.0.lock().unwrap() = Some(draft.clone());
        Ok(())
    }

    fn clear(&self) -> Result<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

/// A push that only remembers which branches it was asked to send.
#[derive(Default)]
pub struct RecordingPusher(Mutex<Vec<String>>);

impl RecordingPusher {
    pub fn pushed(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl crate::comments::domain::BranchPusher for RecordingPusher {
    fn push(&self, branch: &str) -> Result<()> {
        self.0.lock().unwrap().push(branch.to_string());
        Ok(())
    }
}

/// The review mode, remembered in memory.
#[derive(Default)]
pub struct InMemoryModeStore(Mutex<Option<crate::comments::domain::StoredMode>>);

impl crate::comments::domain::ModeStore for InMemoryModeStore {
    fn read(&self) -> Result<Option<crate::comments::domain::StoredMode>> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn write(&self, mode: &crate::comments::domain::StoredMode) -> Result<()> {
        *self.0.lock().unwrap() = Some(mode.clone());
        Ok(())
    }
}

/// Host-scoped credentials for publisher tests; never consults the real gh login.
#[derive(Default)]
pub struct FakeCredentials {
    token: Mutex<Option<(String, String)>>,
}

impl FakeCredentials {
    pub fn set(&self, host: &str, token: &str) -> Result<()> {
        *self.token.lock().unwrap() = Some((host.to_string(), token.to_string()));
        Ok(())
    }
}

impl crate::comments::domain::Credentials for FakeCredentials {
    fn token(&self, host: &str) -> Result<Option<String>> {
        Ok(self
            .token
            .lock()
            .unwrap()
            .as_ref()
            .filter(|(saved, _)| saved == host)
            .map(|(_, token)| token.clone()))
    }
}

/// Comments in memory, for the use cases that only care what is in the store.
#[derive(Default)]
pub struct InMemoryComments {
    comments: Mutex<Vec<crate::comments::domain::Comment>>,
}

impl crate::comments::domain::CommentStore for InMemoryComments {
    fn list(&self) -> Result<crate::comments::domain::Found> {
        Ok(crate::comments::domain::Found {
            comments: self.comments.lock().unwrap().clone(),
            drifted: vec![],
            unreadable: vec![],
        })
    }

    fn save(&self, comment: &crate::comments::domain::Comment) -> Result<()> {
        let mut all = self.comments.lock().unwrap();
        match all.iter().position(|c| c.id == comment.id) {
            Some(at) => all[at] = comment.clone(),
            None => all.push(comment.clone()),
        }
        Ok(())
    }

    fn close(&self, id: &str) -> Result<bool> {
        let mut all = self.comments.lock().unwrap();
        let before = all.len();
        all.retain(|c| c.id != id);
        Ok(all.len() != before)
    }
}
pub struct FixedServerUseCases(pub crate::server::ServerUseCases);

impl crate::server::ServerUseCaseFactory for FixedServerUseCases {
    fn build(
        &self,
        _: crate::diff::domain::ScopeRequest,
        _: Option<crate::agent::domain::AgentAddress>,
    ) -> crate::error::Result<crate::server::ServerUseCases> {
        Ok(self.0.clone())
    }
}

impl crate::diff::domain::HeadSource for FakeDiffSource {
    fn read_head(&self) -> Result<crate::diff::domain::HeadState> {
        if let Some(read) = self.head_reads.lock().unwrap().pop_front() {
            return read;
        }
        Ok(crate::diff::domain::HeadState {
            reference: Some(format!("refs/heads/{}", self.scope.branch)),
            commit: self.scope.head_sha.clone(),
        })
    }
}

#[derive(Default)]
pub struct InMemoryConfigRepository(std::sync::Mutex<crate::config::domain::Config>);

impl crate::config::domain::ConfigRepository for InMemoryConfigRepository {
    fn read(&self) -> crate::error::Result<crate::config::domain::Config> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn write(&self, config: &crate::config::domain::Config) -> crate::error::Result<()> {
        *self.0.lock().unwrap() = config.clone();
        Ok(())
    }
}

/// A configuration file that is there and cannot be read, for the callers that
/// have to refuse rather than fall back to defaults.
pub struct BrokenConfigRepository;

impl crate::config::domain::ConfigRepository for BrokenConfigRepository {
    fn read(&self) -> crate::error::Result<crate::config::domain::Config> {
        Err(crate::error::Error::msg(
            "invalid configuration at config.json: broken on purpose",
        ))
    }

    fn write(&self, _: &crate::config::domain::Config) -> crate::error::Result<()> {
        Err(crate::error::Error::msg("not writable"))
    }
}

/// A session that is gone, for the callers that must not record a send.
pub struct RefusingChannel;

impl crate::agent::domain::AgentChannel for RefusingChannel {
    fn harness(&self) -> &'static str {
        "Claude Code"
    }

    fn send(&self, _: &str) -> std::result::Result<(), crate::agent::domain::AgentError> {
        Err(crate::agent::domain::AgentError::Gone {
            harness: "Claude Code",
        })
    }
}

/// A session that takes every message and keeps it, which is the whole
/// contract: the real ones answer nothing back either.
#[derive(Default)]
pub struct RecordingChannel(Mutex<Vec<String>>);

impl RecordingChannel {
    pub fn sent(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl crate::agent::domain::AgentChannel for RecordingChannel {
    fn harness(&self) -> &'static str {
        "Claude Code"
    }

    fn send(&self, text: &str) -> std::result::Result<(), crate::agent::domain::AgentError> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(())
    }
}

/// The user's lenses, kept in memory.
#[derive(Default)]
pub struct InMemoryLensCatalog {
    catalog: Mutex<crate::lenses::domain::LensCatalog>,
    write_error: Option<String>,
}

impl InMemoryLensCatalog {
    pub fn with(catalog: crate::lenses::domain::LensCatalog) -> Self {
        Self {
            catalog: Mutex::new(catalog),
            write_error: None,
        }
    }

    pub fn failing_writes(mut self, message: &str) -> Self {
        self.write_error = Some(message.into());
        self
    }
}

impl crate::lenses::domain::LensCatalogRepository for InMemoryLensCatalog {
    fn read(&self) -> crate::error::Result<crate::lenses::domain::LensCatalog> {
        Ok(self.catalog.lock().unwrap().clone())
    }

    fn write(&self, catalog: &crate::lenses::domain::LensCatalog) -> crate::error::Result<()> {
        if let Some(message) = &self.write_error {
            return Err(crate::error::Error::msg(message));
        }
        *self.catalog.lock().unwrap() = catalog.clone();
        Ok(())
    }
}

/// Lens answers kept in memory, keyed the way the JSON store keys its files,
/// so a collision on the key behaves as it does on disk.
#[derive(Default)]
pub struct InMemoryLensAnswers(Mutex<Vec<crate::lenses::domain::LensAnswer>>);

impl crate::lenses::domain::LensAnswerRepository for InMemoryLensAnswers {
    fn replace(&self, answers: &[crate::lenses::domain::LensAnswer]) -> Result<()> {
        *self.0.lock().unwrap() = answers.to_vec();
        Ok(())
    }
    fn all(&self) -> crate::error::Result<Vec<crate::lenses::domain::LensAnswer>> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn find(
        &self,
        lens: &crate::lenses::domain::LensId,
        target: &crate::lenses::domain::LensTarget,
    ) -> crate::error::Result<Option<crate::lenses::domain::LensAnswer>> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|a| &a.lens == lens && a.target.file_name() == target.file_name())
            .cloned())
    }

    fn write(&self, answer: &crate::lenses::domain::LensAnswer) -> crate::error::Result<()> {
        let mut all = self.0.lock().unwrap();
        all.retain(|a| {
            !(a.lens == answer.lens && a.target.file_name() == answer.target.file_name())
        });
        all.push(answer.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! The fakes held to what the real adapters do. A fake more permissive
    //! than the thing it stands in for lets a test pass over behaviour that
    //! does not exist.

    use super::*;
    use crate::comments::domain::{PendingReview, ReadMarks, RemoteState};
    use crate::diff::domain::FileDiffSource;

    #[test]
    fn a_diff_from_a_commit_the_history_does_not_have_is_refused() {
        let source = FakeDiffSource::with_paths(&["a.rs"]);
        assert!(source.file_diff_between("nowhere", "head", "a.rs").is_err());
        assert!(
            source
                .file_diff_between("base", "head", "a.rs")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_mark_on_a_file_the_pull_request_does_not_hold_is_not_taken() {
        let host = FakePublisher::ready_at("head").holding_files(vec!["a.rs".into()]);
        assert_eq!(
            host.mark_read("PR", &["a.rs".into(), "elsewhere.rs".into()])
                .unwrap(),
            1
        );
        assert!(
            host.mark_read("PR", &["elsewhere.rs".into()]).is_err(),
            "GitHub refuses when it takes none"
        );
        assert!(host.mark_unread("PR", &["elsewhere.rs".into()]).is_err());
    }

    #[test]
    fn editing_a_comment_that_is_not_there_is_refused_and_a_submitted_one_stays_submitted() {
        let host = FakePublisher::ready_at("head").holding(
            "PRRC_sent",
            RemoteState::Published {
                body: "Old.".into(),
                url: "https://example.test/1".into(),
            },
        );
        assert!(host.edit_pending("PRRC_missing", "x").is_err());

        host.edit_pending("PRRC_sent", "New.").unwrap();
        assert_eq!(
            host.state_of("PRRC_sent"),
            RemoteState::Published {
                body: "New.".into(),
                url: "https://example.test/1".into(),
            }
        );
    }
}

pub fn catalog_edits(
    repository: Arc<dyn crate::lenses::domain::LensCatalogRepository>,
) -> crate::lenses::application::CatalogEdits {
    crate::lenses::application::CatalogEdits::new(
        repository,
        Arc::new(FakeConfigPublisher::default()),
    )
}

#[derive(Default)]
pub struct FakeConfigPublisher {
    attempts: Mutex<Vec<crate::lenses::domain::EffectiveCatalog>>,
    error: Option<String>,
}

impl FakeConfigPublisher {
    pub fn failing(message: &str) -> Self {
        Self {
            error: Some(message.into()),
            ..Self::default()
        }
    }

    pub fn attempts(&self) -> Vec<crate::lenses::domain::EffectiveCatalog> {
        self.attempts.lock().unwrap().clone()
    }
}

impl crate::lenses::domain::ConfigPublished for FakeConfigPublisher {
    fn published(
        &self,
        catalog: &crate::lenses::domain::EffectiveCatalog,
    ) -> crate::error::Result<()> {
        self.attempts.lock().unwrap().push(catalog.clone());
        if let Some(message) = &self.error {
            return Err(crate::error::Error::msg(message));
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct InMemoryReviewDefinitions(Mutex<Option<crate::lenses::domain::EffectiveCatalog>>);
impl crate::lenses::domain::ReviewDefinitions for InMemoryReviewDefinitions {
    fn load(&self) -> Result<Option<crate::lenses::domain::EffectiveCatalog>> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save(&self, catalog: &crate::lenses::domain::EffectiveCatalog) -> Result<()> {
        *self.0.lock().unwrap() = Some(catalog.clone());
        Ok(())
    }
}

pub fn submission(lens: &str, text: &str) -> crate::lenses::domain::AnswerSubmission {
    use crate::lenses::domain::*;
    AnswerSubmission {
        instructions_version: LensCatalog::default()
            .instructions_version(&LensId::parse(lens).unwrap())
            .unwrap(),
        text: text.into(),
        references: vec![],
        highlights: vec![],
        represented_paths: Default::default(),
    }
}

/// Authoring and reading the same saved block through real use cases over shared fake ports.
pub struct LensFixture {
    pub map: MapServices,
    pub scope: crate::diff::application::ReviewScope,
    pub diffs: crate::diff::application::FileDiffs,
    pub catalog: Arc<InMemoryLensCatalog>,
    pub answers: Arc<InMemoryLensAnswers>,
    pub progress: crate::progress::application::ProgressStore,
}

impl LensFixture {
    pub fn new(paths: &[&str]) -> Self {
        let (map, scope) = with_block(paths);
        let source = paths
            .iter()
            .fold(FakeDiffSource::with_paths(paths), |source, path| {
                source.with_line_count(path, 100)
            });
        let diffs = crate::diff::application::FileDiffs::new(Arc::new(source));
        Self {
            map,
            scope,
            progress: crate::progress::application::ProgressStore::new(
                Arc::new(InMemoryProgressRepository::default()),
                diffs.clone(),
            ),
            diffs,
            catalog: Arc::new(InMemoryLensCatalog::default()),
            answers: Arc::new(InMemoryLensAnswers::default()),
        }
    }

    pub fn review(&self) -> crate::lenses::application::GetReviewWithLenses {
        crate::lenses::application::GetReviewWithLenses::new(
            crate::map::application::GetReview::new(
                self.map.versions.clone(),
                self.scope.clone(),
                self.progress.clone(),
            ),
            self.catalog.clone(),
            self.answers.clone(),
            self.scope.clone(),
            self.diffs.clone(),
        )
    }

    pub fn answer(
        &self,
        lens: &str,
        aim: crate::lenses::application::Aim,
        text: &str,
    ) -> crate::lenses::domain::LensAnswer {
        use crate::lenses::domain::LensCatalogRepository;
        let id = crate::lenses::domain::LensId::parse(lens).unwrap();
        let mut input = submission(lens, text);
        input.instructions_version = self
            .catalog
            .read()
            .unwrap()
            .instructions_version(&id)
            .unwrap();
        crate::lenses::application::WriteAnswer::new(
            self.catalog.clone(),
            self.answers.clone(),
            self.scope.clone(),
            self.diffs.clone(),
            self.map.versions.clone(),
        )
        .execute(&id, aim, input)
        .expect("the fixture answer must be valid")
    }
}

#[derive(Default)]
pub struct FakeProviders(pub Option<ModelOptions>);

impl ProviderDirectory for FakeProviders {
    fn choices(&self) -> Result<Vec<RecipientOption>> {
        let Some(options) = &self.0 else {
            return Ok(vec![]);
        };
        Ok(AgentDomain::ALL
            .into_iter()
            .map(|domain| RecipientOption {
                domain,
                recipient: Recipient::Independent {
                    provider: ProviderId::parse("local").unwrap(),
                },
                harness: "Claude Code".into(),
                label: "Local".into(),
                model: options.model().map(str::to_owned),
                effort: options.effort().map(str::to_owned),
            })
            .collect())
    }
    fn select(&self, _domain: AgentDomain, id: &ProviderId) -> Result<SelectedProvider> {
        self.restore(
            id,
            self.0
                .clone()
                .ok_or(crate::agent::domain::AgentError::NoProvider)?,
        )
    }
    fn restore(&self, id: &ProviderId, options: ModelOptions) -> Result<SelectedProvider> {
        if id.as_str() != "local" || self.0.is_none() {
            return Err(crate::agent::domain::AgentError::NoProvider.into());
        }
        Ok(SelectedProvider {
            runtime: Arc::new(EchoOptions),
            id: id.clone(),
            options,
            provider: Provider {
                label: "Local".into(),
                harness: Harness::ClaudeCode,
                executable: None,
                env: Default::default(),
            },
        })
    }
}

struct EchoOptions;
impl ProviderTurn for EchoOptions {
    fn run(
        &self,
        _: &Provider,
        options: &ModelOptions,
        _: &std::path::Path,
        _: &str,
    ) -> Result<String> {
        Ok(format!(
            "{} {}",
            options.model().unwrap_or_default(),
            options.effort().unwrap_or_default()
        ))
    }
}

pub struct FakeReviewRegistry(pub Vec<Vec<ReviewInfo>>);
impl ReviewRegistry for FakeReviewRegistry {
    fn servers(&self) -> Result<Vec<Box<dyn ReviewHost>>> {
        Ok(self
            .0
            .iter()
            .map(|rows| Box::new(FakeReviewHost(rows.clone())) as Box<dyn ReviewHost>)
            .collect())
    }
}
struct FakeReviewHost(Vec<ReviewInfo>);
impl ReviewHost for FakeReviewHost {
    fn port(&self) -> u16 {
        4600
    }
    fn reviews(&self) -> Result<Vec<ReviewInfo>> {
        Ok(self.0.clone())
    }
    fn connect_agent(&self, id: &str, _: &AgentAddress) -> Result<()> {
        if self.0.iter().any(|r| r.id == id) {
            return Ok(());
        }
        Err(crate::review_sessions::domain::SessionError::Closed.into())
    }
    fn open_review(&self, _: &OpenRequest) -> Result<ReviewInfo> {
        panic!("Connecting must not open a review")
    }
    fn close_review(&self, _: &str) -> Result<()> {
        panic!("Connecting must not close a review")
    }
}
