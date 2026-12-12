//! The composition root.
//!
//! The only place in the program that names a concrete implementation, and the
//! only place that assembles a use case out of services. A command receives use
//! cases; it never sees a service, a repository or a port.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::agent::domain::AgentAddress;
use crate::agent::domain::AgentChannel;
use crate::agent::infra::{AcpChannel, ClaudeSocket, CodexQueue};
use crate::comments::application::{
    AcknowledgeThread, AddThread, AdvanceQueue, CheckReadMarks, ChooseMode, CloseThread,
    CommentReach, Comments, Dispatch, EditPending, GeneratePending, GeneratePullDraft, ListThreads,
    OpenPullRequest, PublishReview, PullRequestGate, PushBranch, RemovePending, ReplyToThread,
    ReviewModes, ReviewReadiness, SendComment, ShowPullDraft, SyncReadMarks, WritePending,
    WritePullDraft,
};
use crate::comments::domain::{
    BranchPusher, Clock, CommentStore, ModeStore, PendingReview, PullDraftStore, PullRequests,
    ReadFiles, ReadMarks,
};
use crate::comments::infra::{
    GhCredentials, GitHub, GitPush, JsonModeStore, JsonPullDraft, Logins, MarkdownComments,
    SystemClock, Unhosted,
};
use crate::config::domain::ConfigRepository;
use crate::config::infra::JsonConfigRepository;
use crate::diff::application::{CommitHistory, FileDiffs, ReviewScope};
use crate::diff::domain::ScopeRequest;
use crate::diff::domain::{CommitHistorySource, FileDiffSource, ReviewScopeSource};
use crate::diff::infra::GixSource;
use crate::error::Result;
use crate::lenses::application::{
    AddLens, DeleteLens, DisableLens, EnableLens, GetReviewWithLenses, KeepAnswer, ListLenses,
    ListReadFiles, PendingAnswers, SeeLens, ShowAnswer, UpdateLens, WriteAnswer,
};
use crate::lenses::domain::{LensAnswerRepository, LensCatalogRepository};
use crate::lenses::infra::{JsonLensAnswers, JsonLensCatalog};
use crate::map::application::{
    AddBlock, AddFile, AddLineNote, CheckMap, DeriveMap, DiscardNote, ExportMap, GetFileDiff,
    GetFileLines, GetReview, GetScope, ImportMap, MapDerivation, MapEditor, MapReconciler,
    MapVersions, MoveBlock, RemoveBlock, RemoveFile, RemoveLineNote, ResetMap, RestoreNote,
    ShowMap, UpdateBlock, UpdateFile, UpdateLineNote,
};
use crate::map::domain::MapRepository;
use crate::map::infra::JsonMapRepository;
use crate::progress::application::{MarkViewed, ProgressStore, UnmarkViewed};
use crate::progress::domain::ProgressRepository;
use crate::progress::infra::JsonProgressRepository;
use crate::server::{
    ConfigUseCases, GitHubCases, ReadingCases, ServerUseCaseFactory, ServerUseCases, ThreadCases,
};
use crate::shared::paths::Workspace;

/// Every use case one invocation can reach.
///
/// A bag, deliberately: the CLI dispatches to all of them, so something has to
/// hold them. What matters is what is *not* here — no ports, no repositories,
/// no services. A command cannot reach past the operation it is performing.
pub struct Ctx {
    pub add_block: AddBlock,
    pub update_block: UpdateBlock,
    pub remove_block: RemoveBlock,
    pub move_block: MoveBlock,

    pub add_file: AddFile,
    pub update_file: UpdateFile,
    pub remove_file: RemoveFile,

    pub add_line_note: AddLineNote,
    pub update_line_note: UpdateLineNote,
    pub remove_line_note: RemoveLineNote,
    pub restore_note: RestoreNote,
    pub discard_note: DiscardNote,

    pub derive_map: DeriveMap,
    pub show_map: ShowMap,
    pub check_map: CheckMap,
    pub reset_map: ResetMap,
    pub export_map: crate::lenses::application::ExportReport,
    pub import_map: crate::lenses::application::ImportReport,
    pub scope: GetScope,

    pub add_thread: AddThread,
    pub list_threads: ListThreads,
    pub reply_to_thread: ReplyToThread,
    pub acknowledge_thread: AcknowledgeThread,
    pub close_thread: CloseThread,
    pub write_pending: WritePending,
    pub edit_pending: EditPending,
    pub remove_pending: RemovePending,
    pub choose_mode: ChooseMode,
    pub readiness: ReviewReadiness,
    pub list_read_files: ListReadFiles,
    pub publish_review: PublishReview,
    pub sync_read_marks: SyncReadMarks,
    pub write_pull_draft: WritePullDraft,

    pub write_answer: WriteAnswer,
    pub keep_answer: KeepAnswer,
    pub pending_answers: PendingAnswers,
    pub show_answer: ShowAnswer,

    git_dir: PathBuf,
    root: PathBuf,
}

/// What a server adds to a context: the session it reports to, and where the
/// user's preferences are read from.
pub struct Serving {
    pub agents: crate::comments::application::AgentWork,
    pub config: Arc<dyn ConfigRepository>,
}

impl Ctx {
    /// Choose the real implementations for the repository farol was invoked in.
    pub fn from_workspace(request: ScopeRequest) -> Result<Self> {
        Self::at(&std::env::current_dir()?, request)
    }

    pub fn at(root: &Path, request: ScopeRequest) -> Result<Self> {
        let workspace = Workspace::discover(root)?;
        let git_dir = workspace.git_dir().to_path_buf();
        let root = workspace.root();
        let name = workspace.name();
        let ports = Ports::of_workspace(workspace, &request, Arc::default())?;
        let shared = Shared::over(&ports);

        let reconciler = MapReconciler::new(shared.scope.clone(), shared.diffs.clone());
        let derivation = MapDerivation::new(
            shared.versions.clone(),
            shared.scope.clone(),
            reconciler,
            ports.maps.clone(),
        );
        let editor = MapEditor::new(
            derivation.clone(),
            shared.versions.clone(),
            ports.maps.clone(),
        );
        let show_answer = ShowAnswer::new(ports.lens_answers.clone(), ports.lens_catalog.clone());
        let write_answer = WriteAnswer::new(
            ports.lens_catalog.clone(),
            ports.lens_answers.clone(),
            shared.scope.clone(),
            shared.diffs.clone(),
            shared.versions.clone(),
        );
        let versions = shared.versions.clone();
        let scope = shared.scope.clone();

        Ok(Self {
            add_block: AddBlock::new(editor.clone()),
            update_block: UpdateBlock::new(editor.clone()),
            remove_block: RemoveBlock::new(editor.clone()),
            move_block: MoveBlock::new(editor.clone()),

            add_file: AddFile::new(editor.clone()),
            update_file: UpdateFile::new(editor.clone()),
            remove_file: RemoveFile::new(editor.clone()),

            add_line_note: AddLineNote::new(editor.clone()),
            update_line_note: UpdateLineNote::new(editor.clone()),
            remove_line_note: RemoveLineNote::new(editor.clone()),
            restore_note: RestoreNote::new(editor.clone()),
            discard_note: DiscardNote::new(editor.clone()),

            derive_map: DeriveMap::new(derivation, versions.clone()),
            show_map: ShowMap::new(versions.clone()),
            check_map: CheckMap::new(versions.clone(), scope.clone()),
            reset_map: ResetMap::new(editor),
            export_map: crate::lenses::application::ExportReport::new(
                ExportMap::new(versions.clone(), scope.clone(), name),
                scope.clone(),
                ports.lens_catalog.clone(),
                ports.lens_answers.clone(),
            ),
            import_map: crate::lenses::application::ImportReport::new(
                ImportMap::new(scope.clone(), ports.maps.clone()),
                ports.review_definitions.clone(),
                ports.lens_answers.clone(),
            ),
            scope: GetScope::new(scope.clone()),

            acknowledge_thread: AcknowledgeThread::new(shared.comments.clone()),
            add_thread: shared.add_thread,
            list_threads: shared.list_threads,
            reply_to_thread: shared.reply_to_thread,
            close_thread: shared.close_thread,
            write_pending: shared.write_pending,
            edit_pending: shared.edit_pending,
            remove_pending: shared.remove_pending,
            choose_mode: shared.choose_mode,
            readiness: shared.readiness,
            list_read_files: shared.list_read_files,
            publish_review: shared.publish_review,
            sync_read_marks: shared.sync_read_marks,
            write_pull_draft: WritePullDraft::new(ports.drafts.clone()),

            keep_answer: KeepAnswer::new(show_answer.clone(), write_answer.clone()),
            write_answer,
            pending_answers: PendingAnswers::new(
                ports.lens_catalog.clone(),
                ports.lens_answers.clone(),
                scope,
                versions,
                shared.diffs.clone(),
            ),
            show_answer,

            git_dir,
            root,
        })
    }

    pub fn git_dir(&self) -> &PathBuf {
        &self.git_dir
    }

    /// The working tree the review is of.
    pub fn root(&self) -> &PathBuf {
        &self.root
    }
}

/// The ports one review runs on.
///
/// The real program chooses them in `of_workspace`; the tests hand in fakes.
/// Both then build the use cases through the same functions, so the server a
/// test exercises is wired exactly as the one a reviewer runs, rather than by a
/// second assembly that drifts from it.
pub struct Ports {
    pub scope: Arc<dyn ReviewScopeSource>,
    pub diffs: Arc<dyn FileDiffSource>,
    pub history: Arc<dyn CommitHistorySource>,
    pub comments: Arc<dyn CommentStore>,
    pub maps: Arc<dyn MapRepository>,
    pub progress: Arc<dyn ProgressRepository>,
    pub lens_catalog: Arc<dyn LensCatalogRepository>,
    pub review_definitions: Arc<dyn crate::lenses::domain::ReviewDefinitions>,
    pub lens_answers: Arc<dyn LensAnswerRepository>,
    pub modes: Arc<dyn ModeStore>,
    pub drafts: Arc<dyn PullDraftStore>,
    pub pulls: Arc<dyn PullRequests>,
    pub pending: Arc<dyn PendingReview>,
    pub marks: Arc<dyn ReadMarks>,
    pub pusher: Arc<dyn BranchPusher>,
    pub clock: Arc<dyn Clock>,
    /// The host the repository's remote is on, for the screen's login hint.
    pub host: Option<String>,
}

impl Ports {
    /// The real implementations for one repository.
    fn of_workspace(
        workspace: Workspace,
        request: &ScopeRequest,
        logins: Arc<Logins>,
    ) -> Result<Self> {
        let branch = workspace.branch().to_string();
        let remote = workspace.remote();
        let host = remote.as_ref().map(|remote| remote.host.clone());
        let comments = Arc::new(MarkdownComments::new(&workspace.store(), &workspace.root()));
        let maps = Arc::new(JsonMapRepository::new(workspace.store()));
        let progress = Arc::new(JsonProgressRepository::new(workspace.store()));
        let lens_answers = Arc::new(JsonLensAnswers::new(workspace.store().lenses_dir()));
        let modes = Arc::new(JsonModeStore::new(workspace.store()));
        let drafts = Arc::new(JsonPullDraft::new(workspace.store()));
        let pusher = Arc::new(GitPush::new(workspace.root()));
        // Read by the CLI too: the session writes answers from the terminal and
        // each one is checked against the user's lenses.
        let review_definitions: Arc<dyn crate::lenses::domain::ReviewDefinitions> =
            Arc::new(crate::lenses::infra::JsonReviewDefinitions::new(
                workspace.store().lenses_dir().join("definitions.json"),
            ));
        let lens_catalog: Arc<dyn LensCatalogRepository> =
            Arc::new(crate::lenses::application::ReviewConfiguration::new(
                lens_catalog()?,
                review_definitions.clone(),
            ));
        let source = Arc::new(GixSource::open(workspace.into_repo(), &branch, request)?);

        // One host behind three ports: each use case is handed the one it
        // needs, the way one GixSource stands behind the three diff ports.
        let (pulls, pending, marks): (
            Arc<dyn PullRequests>,
            Arc<dyn PendingReview>,
            Arc<dyn ReadMarks>,
        ) = match remote {
            Some(remote) => {
                let github = Arc::new(GitHub::new(
                    remote,
                    Arc::new(GhCredentials::new("gh")),
                    logins,
                ));
                (github.clone(), github.clone(), github)
            }
            None => {
                let unhosted = Arc::new(Unhosted);
                (unhosted.clone(), unhosted.clone(), unhosted)
            }
        };

        Ok(Self {
            scope: source.clone(),
            diffs: source.clone(),
            history: source,
            comments,
            maps,
            progress,
            lens_catalog,
            review_definitions,
            lens_answers,
            modes,
            drafts,
            pulls,
            pending,
            marks,
            pusher,
            clock: Arc::new(SystemClock),
            host,
        })
    }
}

/// The server's use cases over a set of ports, for one request.
///
/// Builds only what a server needs: a request used to assemble the whole CLI
/// bag as well and throw it away.
pub fn server_use_cases(ports: &Ports, serving: Serving) -> ServerUseCases {
    let shared = Shared::over(ports);
    let agents = serving.agents;
    let get_threads =
        crate::comments::application::GetThreads::new(shared.comments.clone(), agents.clone());
    // One per request, over the threads as stored: the queue is the threads.
    let dispatch = Dispatch::new(
        shared.comments.clone(),
        agents,
        serving.config.clone(),
        shared.modes.clone(),
        shared.write_pending.clone(),
    );
    ServerUseCases {
        reading: ReadingCases {
            scope: GetScope::new(shared.scope.clone()),
            review: shared.review.clone(),
            see_lens: SeeLens::new(shared.review.clone(), shared.progress.clone()),
            file_diff: GetFileDiff::new(shared.diffs.clone()),
            file_lines: GetFileLines::new(shared.scope.clone()),
            mark_viewed: MarkViewed::new(shared.progress.clone()),
            unmark_viewed: UnmarkViewed::new(shared.progress.clone()),
        },
        threads: ThreadCases {
            get_threads,
            add_thread: shared.add_thread,
            reply_to_thread: shared.reply_to_thread,
            close_thread: shared.close_thread,
            send_comment: SendComment::new(dispatch.clone()),
            advance_queue: AdvanceQueue::new(dispatch.clone()),
        },
        github: GitHubCases {
            generate_pull_draft: GeneratePullDraft::new(
                dispatch.clone(),
                serving.config.clone(),
                shared.modes.clone(),
                shared.scope.clone(),
                WritePullDraft::new(ports.drafts.clone()),
            ),
            generate_pending: GeneratePending::new(shared.comments.clone(), dispatch),
            push_branch: PushBranch::new(shared.gate.clone(), ports.pusher.clone()),
            show_pull_draft: ShowPullDraft::new(ports.drafts.clone()),
            open_pull_request: OpenPullRequest::new(
                shared.gate.clone(),
                ports.pulls.clone(),
                ports.pusher.clone(),
                shared.scope.clone(),
                ports.drafts.clone(),
            ),
            write_pending: shared.write_pending,
            edit_pending: shared.edit_pending,
            remove_pending: shared.remove_pending,
            choose_mode: shared.choose_mode,
            readiness: shared.readiness,
            publish_review: shared.publish_review,
            sync_read_marks: shared.sync_read_marks,
            check_read_marks: shared.check_read_marks,
        },
    }
}

/// The files read, as the lenses' use case answers it, behind the port the
/// comments' use cases take: they learn a list of paths, not how it is made.
struct LensAwareReads(ListReadFiles);

impl ReadFiles for LensAwareReads {
    fn read(&self) -> Result<Vec<String>> {
        self.0.execute()
    }
}

/// What the CLI and the server both build from the ports, built once here so
/// the two can only differ in what they add on top.
struct Shared {
    scope: ReviewScope,
    diffs: FileDiffs,
    versions: MapVersions,
    progress: ProgressStore,
    modes: ReviewModes,
    gate: PullRequestGate,
    review: GetReviewWithLenses,
    comments: Comments,
    add_thread: AddThread,
    reply_to_thread: ReplyToThread,
    list_threads: ListThreads,
    close_thread: CloseThread,
    write_pending: WritePending,
    edit_pending: EditPending,
    remove_pending: RemovePending,
    choose_mode: ChooseMode,
    readiness: ReviewReadiness,
    list_read_files: ListReadFiles,
    publish_review: PublishReview,
    sync_read_marks: SyncReadMarks,
    check_read_marks: CheckReadMarks,
}

impl Shared {
    fn over(ports: &Ports) -> Self {
        let scope = ReviewScope::new(ports.scope.clone());
        let diffs = FileDiffs::new(ports.diffs.clone());
        let history = CommitHistory::new(ports.history.clone());
        let comments = Comments::new(
            ports.comments.clone(),
            GetScope::new(scope.clone()),
            CommentReach::new(scope.clone(), diffs.clone()),
            ports.clock.clone(),
        );
        let versions = MapVersions::new(scope.clone(), history.clone(), ports.maps.clone());
        let progress = ProgressStore::new(ports.progress.clone(), diffs.clone());
        let modes = ReviewModes::new(ports.modes.clone());
        let review = GetReviewWithLenses::new(
            GetReview::new(versions.clone(), scope.clone(), progress.clone()),
            ports.lens_catalog.clone(),
            ports.lens_answers.clone(),
            scope.clone(),
            diffs.clone(),
        );
        let list_read_files = ListReadFiles::new(progress.clone(), scope.clone(), review.clone());
        let read: Arc<dyn ReadFiles> = Arc::new(LensAwareReads(list_read_files.clone()));
        let gate = PullRequestGate::new(ports.pulls.clone(), scope.clone(), history);
        Self {
            list_read_files,
            readiness: ReviewReadiness::new(
                gate.clone(),
                modes.clone(),
                comments.clone(),
                ports.pending.clone(),
                ports.host.clone(),
            ),
            sync_read_marks: SyncReadMarks::new(gate.clone(), ports.marks.clone(), read.clone()),
            check_read_marks: CheckReadMarks::new(gate.clone(), ports.marks.clone(), read.clone()),
            publish_review: PublishReview::new(
                comments.clone(),
                gate.clone(),
                ports.pending.clone(),
                ports.marks.clone(),
                read,
            ),
            close_thread: CloseThread::new(comments.clone()),
            add_thread: AddThread::new(comments.clone()),
            reply_to_thread: ReplyToThread::new(comments.clone()),
            list_threads: ListThreads::new(comments.clone()),
            write_pending: WritePending::new(
                comments.clone(),
                gate.clone(),
                ports.pending.clone(),
                modes.clone(),
            ),
            edit_pending: EditPending::new(ports.pending.clone()),
            remove_pending: RemovePending::new(comments.clone(), ports.pending.clone()),
            choose_mode: ChooseMode::new(modes.clone()),
            scope,
            diffs,
            versions,
            progress,
            modes,
            gate,
            review,
            comments,
        }
    }
}

pub fn connect_agent() -> Result<crate::review_sessions::application::ConnectAgent> {
    Ok(crate::review_sessions::application::ConnectAgent::new(
        Arc::new(registry()?),
    ))
}

pub fn list_reviews() -> Result<crate::review_sessions::application::ListReviews> {
    Ok(crate::review_sessions::application::ListReviews::new(
        Arc::new(registry()?),
    ))
}

pub fn close_review() -> Result<crate::review_sessions::application::CloseReview> {
    Ok(crate::review_sessions::application::CloseReview::new(
        Arc::new(registry()?),
    ))
}

pub fn open_review() -> Result<crate::review_sessions::application::OpenReview> {
    let registry = Arc::new(registry()?);
    Ok(crate::review_sessions::application::OpenReview::new(
        registry.clone(),
        Arc::new(LocalLauncher { registry }),
        config_repository()?,
    ))
}

struct LocalLauncher {
    registry: Arc<crate::server::Registry>,
}

impl crate::review_sessions::domain::ReviewLauncher for LocalLauncher {
    fn show(&self, port: u16, review: &crate::review_sessions::domain::ReviewInfo) {
        crate::server::open_browser(&review.url(port));
    }

    fn detached(&self) -> Result<Box<dyn crate::review_sessions::domain::ReviewHost>> {
        Ok(Box::new(crate::server::detach::spawn(&self.registry)?))
    }

    fn foreground(
        &self,
        request: crate::review_sessions::domain::OpenRequest,
        port: Option<u16>,
        browser: bool,
    ) -> Result<()> {
        review_server(
            self.registry.clone(),
            request,
            port.unwrap_or(crate::server::FIRST_PORT),
            config_cases()?,
            browser,
        )?
        .run()
    }
}

fn review_server(
    registry: Arc<crate::server::Registry>,
    request: crate::server::OpenRequest,
    port: u16,
    preferences: ConfigUseCases,
    open_browser: bool,
) -> Result<crate::server::Server> {
    use crate::review_sessions::{application::RegisterReviewNames, infra::JsonNameBookRepository};
    let repository = JsonNameBookRepository::new(registry.state_dir());
    Ok(crate::server::Server::new(crate::server::ServeConfig {
        names: RegisterReviewNames::new(Box::new(repository))?,
        request,
        prepare: prepare_review,
        attach_agent: crate::review_sessions::application::AttachAgent::new,
        port,
        registry,
        preferences,
        open_browser,
    }))
}

/// The list of servers running on this machine, wherever the environment
/// says it lives.
fn registry() -> Result<crate::server::Registry> {
    crate::server::Registry::open()
}

pub fn config_cases() -> Result<ConfigUseCases> {
    Ok(ConfigUseCases::new(
        config_repository()?,
        lens_catalog()?,
        agent_settings(crate::shared::paths::config_dir()?),
        Arc::new(SkillPublisher(skill_cases()?.1)),
    ))
}

/// The session this process was started from, read off what its harness
/// exported. Read here and not by the adapters, which take what they are given.
pub fn agent_here() -> Option<AgentAddress> {
    AgentAddress::from_env(|name| std::env::var(name).ok())
}

/// Which harness this process was started from, by the name the screen uses.
pub fn harness_here() -> Option<&'static str> {
    agent_here().map(|address| address.harness().name())
}

/// The one place that knows which harness speaks through which transport.
fn channel(address: AgentAddress, root: &Path) -> Arc<dyn AgentChannel> {
    let (fallback, executable, session): (Arc<dyn AgentChannel>, _, _) = match address {
        AgentAddress::ClaudeCode {
            socket,
            token,
            session,
        } => (
            Arc::new(ClaudeSocket::new(socket, token)),
            "claude-agent-acp",
            session,
        ),
        AgentAddress::Codex { thread } => (
            Arc::new(CodexQueue::new("codex", thread.clone())),
            "codex-acp",
            Some(thread),
        ),
    };
    match session {
        Some(id) => Arc::new(AcpChannel::new(fallback, executable, id, root.to_owned())),
        None => fallback,
    }
}

fn agent_settings(dir: PathBuf) -> crate::config::application::AgentSettings {
    use crate::config::{application::AgentSettings, infra::FileAgentPreferences};
    AgentSettings::new(
        Arc::new(FileAgentPreferences::new(dir)),
        crate::agent::domain::ProviderRuntimes {
            claude: Arc::new(crate::agent::infra::ClaudeCli),
            codex: Arc::new(crate::agent::infra::CodexAppServer),
        },
    )
}
#[cfg(test)]
pub fn test_agent_work(
    channel: Option<Arc<dyn AgentChannel>>,
    root: &Path,
    admission: crate::comments::application::Admission,
) -> crate::comments::application::AgentWork {
    crate::comments::application::AgentWork::new(
        Arc::new(crate::testing::FakeProviders::default()),
        admission,
        root.into(),
        root.into(),
        channel.map(|c| ("test-session".into(), c)),
    )
}

fn lens_catalog() -> Result<Arc<dyn LensCatalogRepository>> {
    Ok(Arc::new(JsonLensCatalog::new(
        crate::shared::paths::config_dir()?,
    )))
}

fn config_repository() -> Result<Arc<dyn ConfigRepository>> {
    Ok(Arc::new(JsonConfigRepository::new(
        crate::shared::paths::config_dir()?,
    )))
}

impl ConfigUseCases {
    pub fn new(
        repo: Arc<dyn crate::config::domain::ConfigRepository>,
        lenses: Arc<dyn LensCatalogRepository>,
        agents: crate::config::application::AgentSettings,
        publisher: Arc<dyn crate::lenses::domain::ConfigPublished>,
    ) -> Self {
        use crate::config::application::{GetAgentSettings, RefreshProvider, SetAgentDomain};
        let get_agents = GetAgentSettings::new(agents.clone());
        let edits = crate::lenses::application::CatalogEdits::new(lenses.clone(), publisher);
        Self {
            set_executable: crate::config::application::SetProviderExecutable::new(agents.clone()),
            set_domain: SetAgentDomain::new(agents.clone()),
            refresh_provider: RefreshProvider::new(agents.clone()),
            provider_logins: crate::config::application::GetProviderLogins::new(agents),
            get_agents,
            list_lenses: ListLenses::new(lenses.clone()),
            add_lens: AddLens::new(edits.clone()),
            update_lens: UpdateLens::new(edits.clone()),
            enable_lens: EnableLens::new(edits.clone()),
            disable_lens: DisableLens::new(edits.clone()),
            delete_lens: DeleteLens::new(edits.clone()),
            set_highlight: crate::lenses::application::SetHighlight(edits.clone()),
            select_highlight: crate::lenses::application::SelectHighlight(edits.clone()),
            edit_catalog: crate::lenses::application::EditCatalog(edits),
            render_skill: crate::skill::application::RenderSkill,
            get: crate::config::application::GetConfig::new(repo.clone()),
            set_setting: crate::config::application::SetSetting::new(repo.clone()),
            reset_setting: crate::config::application::ResetSetting::new(repo),
        }
    }
}

pub fn check_head(root: &Path) -> Result<crate::diff::application::CheckHead> {
    let workspace = Workspace::discover(root)?;
    Ok(crate::diff::application::CheckHead::new(Arc::new(
        crate::diff::infra::GixHead::new(workspace.into_repo()),
    )))
}

pub fn server_factory(root: PathBuf) -> Result<Arc<dyn ServerUseCaseFactory>> {
    Ok(Arc::new(WorkspaceUseCases {
        root,
        config: config_repository()?,
        logins: Arc::default(),
    }))
}

impl ServerUseCaseFactory for WorkspaceUseCases {
    fn build(&self, request: ScopeRequest, agent: Option<AgentAddress>) -> Result<ServerUseCases> {
        let workspace = Workspace::discover(&self.root)?;
        if workspace.root().canonicalize()? != self.root {
            return Err(crate::error::Error::msg(
                "worktree unavailable. Open the review from its checkout.",
            ));
        }
        let review = workspace.store().pull_draft_file();
        let ports = Ports::of_workspace(workspace, &request, self.logins.clone())?;
        static ADMISSION: std::sync::OnceLock<crate::comments::application::Admission> =
            std::sync::OnceLock::new();
        let agents = crate::comments::application::AgentWork::new(
            Arc::new(agent_settings(crate::shared::paths::config_dir()?)),
            ADMISSION.get_or_init(Default::default).clone(),
            self.root.clone(),
            review,
            agent.map(|a| {
                let key = a.session_key();
                (key, channel(a, &self.root))
            }),
        );
        Ok(server_use_cases(
            &ports,
            Serving {
                agents,
                config: self.config.clone(),
            },
        ))
    }
}

struct WorkspaceUseCases {
    root: PathBuf,
    config: Arc<dyn ConfigRepository>,
    /// Here, because this outlives every request it builds for.
    logins: Arc<Logins>,
}

pub fn prepare_review(
    root: &Path,
    config: &crate::server::SessionConfig,
) -> Result<crate::server::Prepared> {
    let workspace = Workspace::discover(root)?;
    if root != workspace.root().canonicalize()? {
        return Err(crate::error::Error::msg(
            "open a review from its worktree root",
        ));
    }
    let ctx = Ctx::at(root, config.scope.clone())?;
    ctx.show_map.require()?;
    let scope = ctx.scope.execute()?;
    let common_dir = workspace.common_dir().canonicalize()?;
    Ok(crate::server::Prepared {
        origin_project: workspace.origin_project(),
        factory: server_factory(root.to_owned())?,
        check_head: check_head(root)?,
        git_dir: workspace.git_dir().canonicalize()?,
        common_dir,
        choose_mode: ctx.choose_mode,
        branch: scope.branch,
        base: scope.base_ref,
    })
}

pub fn skill_cases() -> Result<(
    crate::skill::application::InstallSkills,
    crate::skill::application::RefreshInstalledSkills,
)> {
    let files: Arc<dyn crate::skill::domain::SkillFiles> = Arc::new(
        crate::skill::infra::LocalSkillFiles::new(crate::shared::paths::config_dir()?),
    );
    let install = crate::skill::application::InstallSkills::new(files.clone());
    let refresh = crate::skill::application::RefreshInstalledSkills::new(files, install.clone());
    Ok((install, refresh))
}

struct SkillPublisher(crate::skill::application::RefreshInstalledSkills);
impl crate::lenses::domain::ConfigPublished for SkillPublisher {
    fn published(&self, catalog: &crate::lenses::domain::EffectiveCatalog) -> Result<()> {
        self.0.execute(catalog)
    }
}

pub fn check_skills() -> Result<crate::skill::application::CheckInstalledSkills> {
    Ok(crate::skill::application::CheckInstalledSkills(Arc::new(
        crate::skill::infra::LocalSkillFiles::new(crate::shared::paths::config_dir()?),
    )))
}
