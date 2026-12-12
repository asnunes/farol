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

  return `Connect this agent session to my existing Farol review for ${bound.repo}/${bound.alias} (branch ${bound.branch}).
Run \`farol connect\` from this session in the worktree at ${bound.root}. Farol needs this session's environment so Ask can send questions back to this conversation.
Keep the existing review server running in the background. The connection remains with that server after the command exits. Do not start another server, open a browser, regenerate the map or change code. Confirm the connection or report the error.`;
}

export function worktreeKey() {
  return bound ? `${bound.repo}/w/${bound.key}` : null;
}

let bound: ReviewInfo | null = null;
