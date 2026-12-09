import { expect, it } from "vitest";
import { block, file, lens, review } from "@/review/diff/testing";
import { withReadMark, type ReadMark } from "./withReadMark";

it("marks the explained file immediately and the remaining files when the last block lens is checked", () => {
  const summary = lens({
    id: "summary",
    key: "block:core:summary",
    target: { kind: "block", slug: "core" },
    representedPaths: ["sql.rs"],
  });

  const architecture = lens({
    id: "architecture",
    key: "block:core:architecture",
    target: { kind: "block", slug: "core" },
  });

  const files = ["sql.rs", "handler.rs", "test.rs"].map((path) =>
    file({ path, missingBlockLenses: ["summary", "architecture"] }),
  );

  const initial = review([
    block("core", files, { lenses: [summary, architecture] }),
  ]);

  const first = withReadMark(initial, mark(summary, true));

  expect(first.blocks[0].files.map((f) => f.viewed)).toEqual([
    true,
    false,
    false,
  ]);
  expect(first.viewedFiles).toBe(1);
  expect(first.blocks[0].viewedFiles).toBe(1);
  expect(first.firstUnread).toBe("lens:block:core:architecture");
  const complete = withReadMark(first, mark(architecture, true));

  expect(complete.blocks[0].files.every((f) => f.viewed)).toBe(true);
  expect(complete.viewedFiles).toBe(3);
  expect(complete.firstUnread).toBeNull();
  expect(initial.blocks[0].files.every((f) => !f.viewed)).toBe(true);
});

it("removes only this lens's contribution while preserving another lens and a direct mark", () => {
  const summary = lens({
    id: "summary",
    key: "block:core:summary",
    target: { kind: "block", slug: "core" },
    seen: true,
    representedPaths: ["shared.rs", "only.rs"],
  });

  const files = [
    file({
      path: "shared.rs",
      viewed: true,
      covered: true,
      seenByLenses: [summary.key, "pr:overview"],
      missingBlockLenses: [],
    }),
    file({
      path: "manual.rs",
      viewed: true,
      directlyViewed: true,
      covered: true,
      missingBlockLenses: [],
    }),
    file({
      path: "only.rs",
      viewed: true,
      covered: true,
      seenByLenses: [summary.key],
      missingBlockLenses: [],
    }),
  ];

  const result = withReadMark(
    review([block("core", files, { lenses: [summary] })]),
    mark(summary, false),
  );

  expect(result.blocks[0].files.map((f) => f.viewed)).toEqual([
    true,
    true,
    false,
  ]);
  expect(result.blocks[0].files[0].seenByLenses).toEqual(["pr:overview"]);
  expect(result.viewedFiles).toBe(2);
});

it("can remove historical credit even when the current explanation already appears unseen", () => {
  const rewritten = lens({
    id: "summary",
    key: "block:core:summary",
    target: { kind: "block", slug: "core" },
    seen: false,
    canRemoveSeenMark: true,
    canMarkSeen: false,
    representedPaths: ["same.rs"],
  });

  const initial = review([
    block(
      "core",
      [
        file({
          path: "same.rs",
          viewed: true,
          covered: true,
          seenByLenses: [rewritten.key],
        }),
      ],
      { lenses: [rewritten] },
    ),
  ]);

  const result = withReadMark(initial, mark(rewritten, false));

  expect(result.viewedFiles).toBe(0);
  expect(result.blocks[0].lenses[0].canRemoveSeenMark).toBe(false);
});

it("does not complete a block while the server says an answer is missing", () => {
  const summary = lens({
    id: "summary",
    key: "block:core:summary",
    target: { kind: "block", slug: "core" },
    representedPaths: ["sql.rs"],
  });

  const missing = lens({
    id: "architecture",
    key: "block:core:architecture",
    target: { kind: "block", slug: "core" },
    state: "missing",
    canMarkSeen: false,
    text: "",
  });

  const initial = review([
    block("core", [file({ path: "sql.rs" }), file({ path: "test.rs" })], {
      lenses: [summary, missing],
    }),
  ]);

  const result = withReadMark(initial, mark(summary, true));

  expect(result.blocks[0].files.map((f) => f.viewed)).toEqual([true, false]);
  expect(result.viewedFiles).toBe(1);
});

it("a PR lens marks only its represented files across blocks", () => {
  const overview = lens({ representedPaths: ["a.rs", "b.rs"] });

  const initial = review(
    [block("one", ["a.rs", "support.rs"]), block("two", ["b.rs"])],
    { lenses: [overview] },
  );

  const result = withReadMark(initial, mark(overview, true));

  expect(result.blocks.map((b) => b.viewedFiles)).toEqual([1, 1]);
  expect(result.viewedFiles).toBe(2);
  expect(result.blocks[0].files[1].viewed).toBe(false);
});

it("a file lens and a direct file check both update the counters immediately", () => {
  const tests = lens({
    id: "tests",
    key: "file:a.rs:tests",
    target: { kind: "file", path: "a.rs" },
    representedPaths: ["a.rs"],
  });

  const initial = review([
    block("core", [
      file({ path: "a.rs", lenses: [tests] }),
      file({ path: "b.rs" }),
    ]),
  ]);

  const fromLens = withReadMark(initial, mark(tests, true));

  const both = withReadMark(fromLens, {
    kind: "file",
    key: "b.rs",
    read: true,
  });

  expect(both.viewedFiles).toBe(2);
  expect(both.blocks[0].viewedFiles).toBe(2);
  expect(
    withReadMark(both, { kind: "file", key: "a.rs", read: false }).viewedFiles,
  ).toBe(2);
});

function mark(value: ReturnType<typeof lens>, read: boolean): ReadMark {
  return {
    kind: "lens",
    key: value.key,
    id: value.id,
    target: value.target!,
    representedPaths: value.representedPaths,
    read,
  };
}
