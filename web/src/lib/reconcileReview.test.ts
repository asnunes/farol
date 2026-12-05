import { expect, it } from "vitest";
import { block, file, lens, review } from "@/review/diff/testing";
import { reconcileReview } from "./reconcileReview";

it("keeps cached diffs paired with their comparison even when a new commit has identical line counts", () => {
  const displayed = review([block("core", ["a.rs"])]);
  const latest = { ...displayed, headSha: "different-commit" };
  expect(reconcileReview(displayed, latest)).toEqual({ review: displayed, updated: true });
});

it("applies progress without marking an older version of a rewritten lens as seen", () => {
  const answer = lens();
  const displayed = review([block("core", ["a.rs"])], { lenses: [answer] });
  const latest = review([block("core", [file({ path: "a.rs", viewed: true })])], {
    lenses: [{ ...answer, text: "A new answer at the same commit", seen: true }],
  });
  const result = reconcileReview(displayed, latest);
  expect(result.updated).toBe(true);
  expect(result.review.lenses).toEqual([answer]);
  expect(result.review.viewedFiles).toBe(1);
});

it("holds back coverage predictions for a file still displayed under its former block", () => {
  const moving = file({ path: "moving.rs", missingBlockLenses: ["summary"] });
  const displayed = review([block("old", [moving])]);
  const latest = review([block("new", [moving])]);
  const result = reconcileReview(displayed, latest);
  expect(result.updated).toBe(true);
  expect(result.review.blocks[0].slug).toBe("old");
  expect(result.review.blocks[0].files[0].missingBlockLenses).toBeNull();
});
