import { SplitSide } from "./SplitSide";
import { StackedRow } from "./StackedRow";
import { useMemo } from "react";
import { cn } from "@/lib/utils";
import { useNarrow } from "@/hooks/useNarrow";
import { LineNotes } from "./LineNotes";
import { AtLine } from "./comment/AtLine";
import { commentedBy, notedBy, notesAt } from "./line";
import { splitRows } from "./split";
import type { SplitRow } from "./split";
import type { Anchor, Commentary } from "./line";
import type { Range } from "./intraline";
import type { Token } from "@/highlight/tokens";
import type { FileView, Hunk } from "@/api";

/** The old side and the new one, facing each other — or stacked, on a screen
 * with room for one column of code rather than two. */
export function SplitLines({
  hunk,
  file,
  coloured,
  marks,
  commentary,
  rows: suppliedRows,
}: SplitLinesProps) {
  const rows = useMemo(
    () => suppliedRows ?? splitRows(hunk.lines),
    [hunk, suppliedRows],
  );

  const stacked = useNarrow();

  return rows.map((row, i) => {
    // A note belongs to the new side, and falls back to the old one for a row
    // that only removes.
    const anchor = row.right ?? row.left;
    const line = anchor === null ? null : hunk.lines[anchor];

    // A comment belongs to the column it was written in, so each side of the
    // row is offered as itself rather than one standing in for the other.
    const at: Anchor = {
      old: row.left === null ? null : hunk.lines[row.left],
      new: row.right === null ? null : hunk.lines[row.right],
    };

    return (
      <div key={i}>
        <div
          data-old={at.old?.oldNumber ?? undefined}
          data-new={at.new?.newNumber ?? undefined}
          className={cn(
            "row",
            stacked ? "stack-row" : "split-row",
            line && notedBy(file, line) && "noted",
            commentedBy(commentary.comments, at) && "commented",
            commentary.select.covers(at) && "picking bg-comment-dim",
          )}
        >
          {stacked ? (
            <StackedRow
              row={row}
              hunk={hunk}
              coloured={coloured}
              marks={marks}
              commentary={commentary}
            />
          ) : (
            <>
              <SplitSide
                index={row.left}
                hunk={hunk}
                coloured={coloured}
                marks={marks}
                side="old"
                commentary={commentary}
              />
              <SplitSide
                index={row.right}
                hunk={hunk}
                coloured={coloured}
                marks={marks}
                side="new"
                commentary={commentary}
              />
            </>
          )}
        </div>

        {line && <LineNotes notes={notesAt(file, line)} />}
        <AtLine at={at} commentary={commentary} />
      </div>
    );
  });
}

type SplitLinesProps = {
  rows?: SplitRow[];
  hunk: Hunk;
  file: FileView;
  coloured: Token[][] | null;
  marks: (Range[] | undefined)[];
  commentary: Commentary;
};
