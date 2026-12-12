//! One review, wired the way the use cases on threads and pending comments
//! need it, so each test says only what is particular to it.

use std::sync::Arc;

use crate::comments::application::{
    AdvanceQueue, CheckReadMarks, CloseThread, Comments, Dispatch, EditPending, GeneratePending,
    PublishReview, PullRequestGate, RemovePending, ReviewModes, SendComment, SyncReadMarks,
    WritePending,
};
use crate::comments::domain::Comment;
use crate::diff::application::{CommitHistory, FileDiffs, ReviewScope};
use crate::diff::domain::Side;
use crate::progress::application::ProgressStore;
use crate::testing::{
    FakeDiffSource, FakePublisher, InMemoryConfigRepository, InMemoryModeStore,
    InMemoryProgressRepository, RecordingChannel, comments_at,
};

pub struct World {
    _dir: tempfile::TempDir,
    admission: super::Admission,
    pub comments: Comments,
    pub publisher: Arc<FakePublisher>,
    pub channel: Arc<RecordingChannel>,
    pub config: Arc<InMemoryConfigRepository>,
    pub modes: ReviewModes,
    pub progress: ProgressStore,
    source: Arc<FakeDiffSource>,
}

impl World {
    /// A pull request by somebody else, showing the commit under review.
    pub fn ready() -> Self {
        Self::with(FakePublisher::ready_at("head"))
    }

    pub fn with(publisher: FakePublisher) -> Self {
        Self::over(publisher, a_file())
    }

    pub fn over(publisher: FakePublisher, source: FakeDiffSource) -> Self {
        // The pull request holds the files under review, as GitHub's would.
        let publisher = publisher.holding_files(source.paths());
        let dir = tempfile::tempdir().unwrap();
        // Unit tests must never launch a provider from the developer's PATH.
        std::fs::create_dir(dir.path().join("agents")).unwrap();
        std::fs::write(
            dir.path().join("agents/providers.json"),
            include_str!("../../../tests/fixtures/unavailable-providers.json"),
        )
        .unwrap();
        let source = Arc::new(source);
        let comments = comments_at(
            dir.path(),
            source.clone(),
            Arc::new(crate::comments::infra::SystemClock),
        );
        let world = Self {
            _dir: dir,
            admission: Default::default(),
            comments,
            publisher: Arc::new(publisher),
            channel: Arc::new(RecordingChannel::default()),
            config: Arc::new(InMemoryConfigRepository::default()),
            modes: ReviewModes::new(Arc::new(InMemoryModeStore::default())),
            progress: ProgressStore::new(
                Arc::new(InMemoryProgressRepository::default()),
                FileDiffs::new(source.clone()),
            ),
            source,
        };
        // What the page does first: ask the pull request, which settles the
        // mode for everything after it.
        if let Ok(readiness) = world.gate().readiness() {
            world.modes.detect(&readiness).unwrap();
        }
        world
    }

    pub fn thread(&self) -> Comment {
        self.comments
            .add_lines("src/a.rs", Side::New, 10, 12, "Why this order?")
            .unwrap()
    }

    pub fn gate(&self) -> PullRequestGate {
        PullRequestGate::new(
            self.publisher.clone(),
            ReviewScope::new(self.source.clone()),
            CommitHistory::new(self.source.clone()),
        )
    }

    pub fn write_pending(&self) -> WritePending {
        WritePending::new(
            self.comments.clone(),
            self.gate(),
            self.publisher.clone(),
            self.modes.clone(),
        )
    }

    pub fn edit_pending(&self) -> EditPending {
        EditPending::new(self.publisher.clone())
    }

    pub fn remove_pending(&self) -> RemovePending {
        RemovePending::new(self.comments.clone(), self.publisher.clone())
    }

    pub fn close_thread(&self) -> CloseThread {
        CloseThread::new(self.comments.clone())
    }

    pub fn generate_pending(&self) -> GeneratePending {
        GeneratePending::new(self.comments.clone(), self.dispatch())
    }

    pub fn send_comment(&self) -> SendComment {
        SendComment::new(self.dispatch())
    }

    pub fn advance_queue(&self) -> AdvanceQueue {
        AdvanceQueue::new(self.dispatch())
    }

    pub(super) fn agents(
        &self,
        channel: Option<Arc<dyn crate::agent::domain::AgentChannel>>,
    ) -> super::AgentWork {
        crate::cmd::test_agent_work(channel, self._dir.path(), self.admission.clone())
    }
    pub(super) fn dispatch(&self) -> Dispatch {
        Dispatch::new(
            self.comments.clone(),
            self.agents(Some(self.channel.clone())),
            self.config.clone(),
            self.modes.clone(),
            self.write_pending(),
        )
    }

    pub fn publish_review(&self) -> PublishReview {
        PublishReview::new(
            self.comments.clone(),
            self.gate(),
            self.publisher.clone(),
            self.publisher.clone(),
            self.read_files(),
        )
    }

    pub fn check_read_marks(&self) -> CheckReadMarks {
        CheckReadMarks::new(self.gate(), self.publisher.clone(), self.read_files())
    }

    pub fn sync_read_marks(&self) -> SyncReadMarks {
        SyncReadMarks::new(self.gate(), self.publisher.clone(), self.read_files())
    }

    /// What the reviewer read: the files ticked and unchanged since. Through
    /// the port, so these tests need no map and no lenses to learn a list of
    /// paths.
    fn read_files(&self) -> Arc<dyn crate::comments::domain::ReadFiles> {
        Arc::new(Ticked {
            progress: self.progress.clone(),
            scope: ReviewScope::new(self.source.clone()),
        })
    }
}

/// The files ticked, with no lens to cover any other.
struct Ticked {
    progress: ProgressStore,
    scope: ReviewScope,
}

impl crate::comments::domain::ReadFiles for Ticked {
    fn read(&self) -> crate::error::Result<Vec<String>> {
        self.progress.current_paths(&self.scope.get()?.files)
    }
}

/// One 200-line file whose diff prints lines 10–14 and 40–42.
fn a_file() -> FakeDiffSource {
    FakeDiffSource::with_paths(&["src/a.rs"])
        .with_line_count("src/a.rs", 200)
        .showing("src/a.rs", vec![hunk(10, 5), hunk(40, 3)])
}

pub fn hunk(start: u32, lines: u32) -> crate::diff::domain::Hunk {
    crate::testing::hunk(start, lines, lines)
}
