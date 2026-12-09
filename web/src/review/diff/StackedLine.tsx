import { cn } from "@/lib/utils";
import { lineTint } from "./lineTint";
import { Code } from "./Code";
import { LineNumber } from "./LineNumber";
import { marker, reachOf } from "./line";
import type { Commentary } from "./line";
import type { Range } from "./intraline";
import type { Token } from "@/highlight/tokens";
import type { Hunk, Side as DiffSide } from "@/api";

/** One changed line on a line of its own: its number under its own side, the
 * other gutter empty, and the code. Three cells, which is one row of the grid. */
export function StackedLine({
  index,
  side,
  hunk,
  coloured,
  marks,
  commentary,
}: StackedLineProps) {
  const line = hunk.lines[index];
  const tint = lineTint(line);

  const number = (
    <LineNumber
      line={line}
      side={side}
      tint={tint}
      reach={reachOf(hunk, side)}
      commentary={commentary}
    />
  );

  const empty = <div className={cn("ln blank", tint)} aria-hidden="true" />;

  return (
    <div className="group/line contents">
      {side === "old" ? number : empty}
      {side === "old" ? empty : number}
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

type StackedLineProps = {
  index: number;
  side: DiffSide;
  hunk: Hunk;
  coloured: Token[][] | null;
  marks: (Range[] | undefined)[];
  commentary: Commentary;
};
