//! What the browser asks about the pull request: its state, the review mode,
//! each thread's pending comment, and submitting the review.
//!
//! Apart from the rest of the routes because these are the ones that reach
//! GitHub. The router still names every path in one place, in the parent.

use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Extension, Json};
use serde::Deserialize;

use super::{away, fail, view};
use crate::server::GitHubCases;

/// The pull request, its mode and each thread's pending comment. Asked of
/// GitHub, so off the request thread.
pub(super) async fn pull_request(Extension(cases): Extension<GitHubCases>) -> impl IntoResponse {
    let answer = away(move || {
        let standing = cases.readiness.execute()?;
        let draft = cases.show_pull_draft.execute(&standing.readiness)?;
        // Only where a sync could run, and never in the way of the rest: a
        // check that fails leaves the button saying nothing about it.
        let synced = (standing.readiness.can_send() && standing.drift.is_none())
            .then(|| cases.check_read_marks.execute().ok())
            .flatten();
        Ok((standing, draft, synced))
    });
    match answer.await {
        Ok((standing, draft, synced)) => {
            Json(view::PullRequestView::of(&standing, draft).with_reads_synced(synced))
                .into_response()
        }
        Err(e) => fail(e),
    }
}

#[derive(Deserialize)]
pub(super) struct PendingBody {
    body: String,
}

/// The reviewer's own words for the pull request: written in the box, or
/// taken from a turn of the conversation. Either way it is the reviewer who
/// sends them, so they are signed by the reviewer.
pub(super) async fn write_pending(
    Extension(cases): Extension<GitHubCases>,
    Path(id): Path<String>,
    Json(pending): Json<PendingBody>,
) -> impl IntoResponse {
    let by = crate::comments::domain::Author::Reviewer;
    match away(move || cases.write_pending.execute(&id, &pending.body, by)).await {
        Ok(comment) => Json(view::CommentView::of(&comment)).into_response(),
        Err(e) => fail(e),
    }
}

pub(super) async fn edit_pending(
    Extension(cases): Extension<GitHubCases>,
    Path(id): Path<String>,
    Json(pending): Json<PendingBody>,
) -> impl IntoResponse {
    match away(move || cases.edit_pending.execute(&id, &pending.body)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => fail(e),
    }
}

pub(super) async fn remove_pending(
    Extension(cases): Extension<GitHubCases>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match away(move || cases.remove_pending.execute(&id)).await {
        Ok(thread) => Json(thread.as_ref().map(view::CommentView::of)).into_response(),
        Err(e) => fail(e),
    }
}

#[derive(Deserialize, Default)]
pub(super) struct GenerateBody {
    /// The reviewer's note for this one comment, from "Generate with
    /// instructions…". Their own words, going to their own agent, the same as
    /// a reply is.
    #[serde(default)]
    instruction: String,
    recipient: Option<crate::agent::domain::Recipient>,
}

pub(super) async fn generate_pending(
    Extension(cases): Extension<GitHubCases>,
    Extension(threads): Extension<crate::server::ThreadCases>,
    Path(id): Path<String>,
    body: Option<Json<GenerateBody>>,
) -> impl IntoResponse {
    let body = body.map(|b| b.0).unwrap_or_default();
    away(move || {
        cases
            .generate_pending
            .execute(&id, &body.instruction, body.recipient)?;
        super::threads::snapshot(&threads)
    })
    .await
    .unwrap_or_else(fail)
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum VerdictBody {
    Comment,
    RequestChanges,
    Approve,
}

#[derive(Deserialize)]
pub(super) struct SubmitBody {
    verdict: VerdictBody,
    #[serde(default)]
    summary: String,
}

/// Only the verdict and the summary travel: what is submitted is the pending
/// review already on the pull request, never text the request carries.
pub(super) async fn submit_review(
    Extension(cases): Extension<GitHubCases>,
    Json(submit): Json<SubmitBody>,
) -> impl IntoResponse {
    use crate::comments::domain::Verdict;
    let verdict = match submit.verdict {
        VerdictBody::Comment => Verdict::Comment,
        VerdictBody::RequestChanges => Verdict::RequestChanges,
        VerdictBody::Approve => Verdict::Approve,
    };
    match away(move || cases.publish_review.execute(verdict, &submit.summary)).await {
        Ok(sent) => Json(view::SentView {
            url: sent.url,
            comments: sent.comments,
            read: sent.read,
            read_failed: sent.read_failed,
        })
        .into_response(),
        Err(e) => fail(e),
    }
}

/// The pull request's read marks made to match the reviewer's here.
pub(super) async fn sync_read_marks(Extension(cases): Extension<GitHubCases>) -> impl IntoResponse {
    match away(move || cases.sync_read_marks.execute()).await {
        Ok(synced) => Json(view::SyncedView {
            number: synced.number,
            marked: synced.marked,
            unmarked: synced.unmarked,
        })
        .into_response(),
        Err(e) => fail(e),
    }
}

/// Push the reviewer's own branch, so the pull request shows what was read.
pub(super) async fn push_branch(Extension(cases): Extension<GitHubCases>) -> impl IntoResponse {
    match away(move || cases.push_branch.execute()).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => fail(e),
    }
}

#[derive(Deserialize)]
pub(super) struct ModeBody {
    mode: crate::comments::domain::ReviewMode,
}

pub(super) async fn choose_mode(
    Extension(cases): Extension<GitHubCases>,
    Json(body): Json<ModeBody>,
) -> impl IntoResponse {
    match away(move || cases.choose_mode.execute(body.mode)).await {
        Ok(choice) => Json(view::ModeView::from(&choice)).into_response(),
        Err(e) => fail(e),
    }
}

#[derive(Deserialize)]
pub(super) struct PullBody {
    title: String,
    #[serde(default)]
    body: String,
}

/// Open the pull request, pushing the branch first when the host has not seen
/// it. GitHub's to answer, so off the request thread.
pub(super) async fn open_pull(
    Extension(cases): Extension<GitHubCases>,
    Json(pull): Json<PullBody>,
) -> impl IntoResponse {
    let draft = crate::comments::domain::PullDraft {
        title: pull.title,
        body: pull.body,
    };
    match away(move || cases.open_pull_request.execute(draft)).await {
        Ok(opened) => Json(view::OpenedPullView {
            number: opened.number,
            url: opened.url,
        })
        .into_response(),
        Err(e) => fail(e),
    }
}

/// Independent generation completes in this request, even when the new
/// draft is identical to the one on disk and no file change is observed.
pub(super) async fn generate_pull_draft(
    Extension(cases): Extension<GitHubCases>,
    body: Option<Json<super::SendBody>>,
) -> impl IntoResponse {
    match away(move || {
        cases
            .generate_pull_draft
            .execute(body.and_then(|b| b.0.recipient))
    })
    .await
    {
        Ok(draft) => Json(view::PullDraftView {
            title: draft.title,
            body: draft.body,
        })
        .into_response(),
        Err(e) => fail(e),
    }
}
