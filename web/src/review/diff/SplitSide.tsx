import { cn } from "@/lib/utils";
import { lineTint } from "./lineTint";
import { Code } from "./Code";
import { LineNumber } from "./LineNumber";
import { marker, reachOf } from "./line";
import type { Commentary } from "./line";
import type { Range } from "./intraline";
import type { Token } from "@/highlight/tokens";
import type { Hunk, Side as DiffSide } from "@/api";

/** One side of a row: its number and its code, or an empty pair where the other
 * side has a line and this one does not.
 *
 * The two cells are separate grid children so the columns line up across every
 * row of the hunk, however the lines wrap. Both sides take a comment, each on
 * its own numbering: the left column is the code that is going, which is as
 * much a part of the change as what replaced it.
 *
 * Which is also why the `+` answers to this half and not to the row. The two
 * columns are two different lines, and raising the right-hand control because
 * the pointer is over the left-hand code would offer a comment on code the
 * reader is not looking at. The wrapper is `contents` so it names the half
 * without becoming a box: the four cells stay grid children of the row and the
 * columns still line up. */
export function SplitSide({
  index,
  hunk,
  coloured,
  marks,
  side,
  commentary,
}: SplitSideProps) {
  if (index === null) {
    return (
      <>
        <div className="ln absent bg-sunken" />
        <div className="code absent bg-sunken" />
      </>
    );
  }

  const line = hunk.lines[index];
  const tint = lineTint(line);

  return (
    <div className="group/line contents">
      <LineNumber
        line={line}
        side={side}
        tint={tint}
        reach={reachOf(hunk, side)}
        commentary={commentary}
      />
      <div className={cn("code", tint)}>
        {marker(line)}{" "}
        <Code
          tokens={coloured?.[index]}
          plain={line.content}
          marks={marks[index]}
        />
      </div>
    </div>
  );
}

type SplitSideProps = {
  index: number | null;
  hunk: Hunk;
  coloured: Token[][] | null;
  marks: (Range[] | undefined)[];
  side: DiffSide;
  commentary: Commentary;
};
