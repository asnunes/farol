import { splitRows } from "./diff/split";
import type { FileDiff, Hunk as DiffHunk, DiffLine } from "@/api";
import type { ReferenceTarget } from "@/wire/ReferenceTarget";

/** Keep replacement pairs together and reconstruct unchanged gaps in the cited side. */
export async function excerpt(
  full: FileDiff,
  target: LinesTarget,
  load: LoadLines,
): Promise<FileDiff> {
  const { side, from, to } = target;
  const hunks: DiffHunk[] = [];
  let cursor = from;
  let shift = 0;

  const number = (line: DiffLine) =>
    side === "old" ? line.oldNumber : line.newNumber;

  const inRange = (line: DiffLine) => {
    const n = number(line);

    return n !== null && n >= from && n <= to;
  };

  async function gap(end: number) {
    if (end < cursor) return;
    const start = cursor;
    const newStart = side === "old" ? start + shift : start;
    const text = await load(target.path, newStart, newStart + end - start);

    if (text.length !== end - start + 1)
      throw new Error("This excerpt changed. Refresh the review.");

    const lines: DiffLine[] = text.map((content, i) => ({
      kind: "context",
      content: content.replace(/\r$/, ""),
      newNumber: newStart + i,
      oldNumber: side === "old" ? start + i : start + i - shift,
    }));

    hunks.push(hunk(lines));
    cursor = end + 1;
  }

  for (const original of full.hunks) {
    const start = side === "old" ? original.oldStart : original.newStart;
    const count = side === "old" ? original.oldLines : original.newLines;
    const end = start + count - 1;

    if (end < from) {
      shift += original.newLines - original.oldLines;
      continue;
    }
    if (start > to) break;

    await gap(Math.min(start - 1, to));

    const lines: DiffLine[] = [];

    for (let i = 0; i < original.lines.length;) {
      const line = original.lines[i];

      if (line.kind === "context") {
        if (inRange(line)) lines.push(line);
        i++;
        continue;
      }

      const run: DiffLine[] = [];

      while (i < original.lines.length && original.lines[i].kind !== "context")
        run.push(original.lines[i++]);
      lines.push(...referencedChanges(run, side, inRange));
    }
    if (lines.length)
      hunks.push(
        hunk(
          lines.map((line) => ({
            ...line,
            content: line.content.replace(/\r$/, ""),
          })),
        ),
      );
    cursor = Math.max(cursor, end + 1);
    shift += original.newLines - original.oldLines;
  }

  await gap(to);

  return { ...full, hunks };
}

function referencedChanges(
  run: DiffLine[],
  side: "old" | "new",
  inRange: (line: DiffLine) => boolean,
): DiffLine[] {
  const rows = splitRows(run);
  const key = side === "old" ? "left" : "right";

  const selected = rows.filter(
    (row) => row[key] !== null && inRange(run[row[key]!]),
  );

  const last = rows
    .map((row) => row[key])
    .filter((index) => index !== null)
    .at(-1);

  // Extra opposite-side lines belong to the final line of a shorter replacement.
  if (selected.some((row) => row[key] === last))
    selected.push(...rows.filter((row) => row[key] === null));

  const indices = new Set(
    selected.flatMap((row) =>
      [row.left, row.right].filter((index) => index !== null),
    ),
  );

  return run.filter((_, index) => indices.has(index));
}

function hunk(lines: DiffLine[]): DiffHunk {
  const old = lines.flatMap((l) => (l.oldNumber === null ? [] : [l.oldNumber]));

  const next = lines.flatMap((l) =>
    l.newNumber === null ? [] : [l.newNumber],
  );

  return {
    oldStart: old[0] ?? 0,
    oldLines: old.length,
    newStart: next[0] ?? 0,
    newLines: next.length,
    lines,
  };
}

type LinesTarget = Extract<ReferenceTarget, { kind: "lines" }>;
type LoadLines = (path: string, from: number, to: number) => Promise<string[]>;
