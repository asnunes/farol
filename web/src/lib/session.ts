import type { ReviewInfo } from "@/wire/ReviewInfo";
export type { ReviewInfo };

/** A document binds once. Later alias changes must never retarget its writes. */
export function bindSession(review: ReviewInfo) {
  if (bound && bound.id !== review.id)
    throw new Error("This page already has a review.");
  bound = review;
}

export function sessionPath(resource = "", id = bound?.id) {
  if (!id) throw new Error("Open a review before using its API.");

  return `/api/sessions/${id}${resource}`;
}

export function reviewPath(row: ReviewInfo) {
  return `/r/${row.repo}/${row.alias}`;
}

export function connectionPrompt() {
  if (!bound) return "";

  return `Link this conversation to the Farol review ${JSON.stringify(bound.repo + "/" + bound.alias)} on branch ${JSON.stringify(bound.branch)} so Ask can send questions here.

Run only \`farol connect\` in the worktree ${JSON.stringify(bound.root)}.

Leave the existing server running in the background and report the result.`;
}

export function worktreeKey() {
  return bound ? `${bound.repo}/w/${bound.key}` : null;
}

let bound: ReviewInfo | null = null;
