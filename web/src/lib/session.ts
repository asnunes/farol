import { createContext } from "react";
import type { ReviewInfo } from "@/wire/ReviewInfo";
export type { ReviewInfo };

/** A document binds once. Later alias changes must never retarget its writes. */
export function bindSession(review: ReviewInfo) {
  if (bound && bound.id !== review.id) throw new Error("This page already has a review.");
  bound = review;
}

export function sessionPath(resource = "") {
  if (!bound) throw new Error("Open a review before using its API.");
  return `/api/sessions/${bound.id}${resource}`;
}

export function reviewPath(row: ReviewInfo) {
  return `/r/${row.repo}/${row.alias}`;
}

export function worktreeKey() {
  return bound ? `${bound.repo}/w/${bound.key}` : null;
}

export const DirectoryContext = createContext<ReviewInfo[]>([]);

let bound: ReviewInfo | null = null;
