import { StackedLine } from "./StackedLine";
import type { SplitRow } from "./split";
import { Code } from "./Code";
import { LineNumber } from "./LineNumber";
import { marker, reachOf } from "./line";
import type { Commentary } from "./line";
import type { Range } from "./intraline";
import type { Token } from "@/highlight/tokens";
import type { Hunk } from "@/api";

/** The same row, where there is width for one column of code rather than two.
 *
 * **A line the change did not touch is printed once.** It is the same line on
 * both sides, and stacked it would arrive twice — the whole unchanged half of a
 * file read through a second time on the screen with least room for it. It
 * keeps both its numbers, one in each gutter, so the old and the new numbering
 * are both there and a comment still has two places to go.
 *
 * A line the change did touch keeps its side. Its number sits in its own
 * gutter and the other gutter is left empty, which is what says which side it
 * is once the two are above each other instead of beside each other — the
 * colour says it too, and the empty gutter says it where colour cannot. */
export function StackedRow({
  row,
  hunk,
  coloured,
  marks,
  commentary,
}: StackedRowProps) {
  // `splitRows` gives a context line the same index on both sides, which is the
  // question being asked here: is this one line or two?
  if (row.left !== null && row.left === row.right) {
    const line = hunk.lines[row.left];

    return (
      <div className="group/line contents">
        <LineNumber
          line={line}
          side="old"
          reach={reachOf(hunk, "old")}
          commentary={commentary}
        />
        <LineNumber
          line={line}
          side="new"
          reach={reachOf(hunk, "new")}
          commentary={commentary}
        />
        <div className="code">
          {marker(line)}{" "}
          <Code
            tokens={coloured?.[row.left]}
            plain={line.content}
            marks={marks[row.left]}
          />
        </div>
      </div>
    );
  }

  return (
    <>
      {row.left !== null && (
        <StackedLine
          index={row.left}
          side="old"
          hunk={hunk}
          coloured={coloured}
          marks={marks}
          commentary={commentary}
        />
      )}
      {row.right !== null && (
        <StackedLine
          index={row.right}
          side="new"
          hunk={hunk}
          coloured={coloured}
          marks={marks}
          commentary={commentary}
        />
      )}
    </>
  );
}

type StackedRowProps = {
  row: SplitRow;
  hunk: Hunk;
  coloured: Token[][] | null;
  marks: (Range[] | undefined)[];
  commentary: Commentary;
};
