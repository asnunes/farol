import { expect, it, vi } from "vitest";
import { excerpt } from "./excerpt";
import { splitRows } from "./diff/split";
import type { FileDiff } from "@/api";

it("reconstructs an old range across two hunks and a shifted unchanged gap", async () => {
  const load = vi.fn(async (_path: string, from: number, to: number) =>
    Array.from({ length: to - from + 1 }, (_, i) => `line ${from + i}\r`),
  );

  const result = await excerpt(
    diff,
    { kind: "lines", path: "a.rs", side: "old", from: 2, to: 8 },
    load,
  );

  const lines = result.hunks.flatMap((h) => h.lines);

  expect(
    lines.filter((l) => l.oldNumber !== null).map((l) => l.oldNumber),
  ).toEqual([2, 3, 4, 5, 6, 7, 8]);
  expect(lines.find((l) => l.oldNumber === 4)).toMatchObject({
    newNumber: 5,
    content: "line 5",
  });
  expect(lines.some((l) => l.kind === "added")).toBe(true);
  expect(lines.some((l) => l.kind === "removed")).toBe(true);
  expect(lines.every((l) => !l.content.endsWith("\r"))).toBe(true);
  expect(splitRows(lines)[0]).toEqual({ left: 0, right: 1 });
  expect(splitRows(lines)[1]).toEqual({ left: null, right: 2 });
  expect(load).toHaveBeenCalledWith("a.rs", 5, 7);
});

it("keeps old replacement rows when a new-side excerpt cites their additions", async () => {
  const result = await excerpt(
    diff,
    { kind: "lines", path: "a.rs", side: "new", from: 2, to: 3 },
    async () => [],
  );

  expect(result.hunks.flatMap((h) => h.lines).map((l) => l.kind)).toEqual([
    "removed",
    "added",
    "added",
  ]);
});

const diff: FileDiff = {
  path: "a.rs",
  status: "modified",
  binary: false,
  additions: 3,
  deletions: 2,
  lineCount: 10,
  hunks: [
    {
      oldStart: 2,
      oldLines: 2,
      newStart: 2,
      newLines: 3,
      lines: [
        { kind: "removed", oldNumber: 2, newNumber: null, content: "before\r" },
        { kind: "added", oldNumber: null, newNumber: 2, content: "after\r" },
        { kind: "added", oldNumber: null, newNumber: 3, content: "extra\r" },
        { kind: "context", oldNumber: 3, newNumber: 4, content: "same\r" },
      ],
    },
    {
      oldStart: 7,
      oldLines: 2,
      newStart: 8,
      newLines: 2,
      lines: [
        { kind: "context", oldNumber: 7, newNumber: 8, content: "same" },
        { kind: "removed", oldNumber: 8, newNumber: null, content: "old" },
        { kind: "added", oldNumber: null, newNumber: 9, content: "new" },
      ],
    },
  ],
};

it.each(["new", "old"] as const)(
  "limits a wholly %s-side file to the cited lines",
  async (side) => {
    const lines = Array.from({ length: 46 }, (_, i) => ({
      kind: side === "new" ? ("added" as const) : ("removed" as const),
      oldNumber: side === "old" ? i + 1 : null,
      newNumber: side === "new" ? i + 1 : null,
      content: `line ${i + 1}`,
    }));

    const full: FileDiff = {
      path: "a.rs",
      status: side === "new" ? "added" : "deleted",
      binary: false,
      additions: side === "new" ? 46 : 0,
      deletions: side === "old" ? 46 : 0,
      lineCount: side === "new" ? 46 : 0,
      hunks: [
        {
          oldStart: side === "old" ? 1 : 0,
          oldLines: side === "old" ? 46 : 0,
          newStart: side === "new" ? 1 : 0,
          newLines: side === "new" ? 46 : 0,
          lines,
        },
      ],
    };

    const load = vi.fn(async () => []);

    const result = await excerpt(
      full,
      { kind: "lines", path: "a.rs", side, from: 28, to: 30 },
      load,
    );

    expect(
      result.hunks
        .flatMap((h) => h.lines)
        .map((line) => (side === "old" ? line.oldNumber : line.newNumber)),
    ).toEqual([28, 29, 30]);
    expect(load).not.toHaveBeenCalled();
  },
);

it.each(["new", "old"] as const)(
  "keeps only the replacement pairs corresponding to the %s-side range",
  async (side) => {
    const removed = Array.from({ length: 10 }, (_, i) => ({
      kind: "removed" as const,
      oldNumber: i + 1,
      newNumber: null,
      content: `old ${i + 1}`,
    }));

    const added = Array.from({ length: 10 }, (_, i) => ({
      kind: "added" as const,
      oldNumber: null,
      newNumber: i + 1,
      content: `new ${i + 1}`,
    }));

    const full: FileDiff = {
      path: "a.rs",
      status: "modified",
      binary: false,
      additions: 10,
      deletions: 10,
      lineCount: 10,
      hunks: [
        {
          oldStart: 1,
          oldLines: 10,
          newStart: 1,
          newLines: 10,
          lines: [...removed, ...added],
        },
      ],
    };

    const result = await excerpt(
      full,
      { kind: "lines", path: "a.rs", side, from: 5, to: 6 },
      async () => [],
    );

    const lines = result.hunks.flatMap((h) => h.lines);

    expect(
      lines.filter((l) => l.oldNumber !== null).map((l) => l.oldNumber),
    ).toEqual([5, 6]);
    expect(
      lines.filter((l) => l.newNumber !== null).map((l) => l.newNumber),
    ).toEqual([5, 6]);
    expect(lines.map((l) => l.kind)).toEqual([
      "removed",
      "removed",
      "added",
      "added",
    ]);
    expect(splitRows(lines)).toEqual([
      { left: 0, right: 2 },
      { left: 1, right: 3 },
    ]);
  },
);
