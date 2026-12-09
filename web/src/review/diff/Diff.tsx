import { useMemo } from "react";
import { useOpened } from "@/hooks/useOpened";
import { DiffHunk } from "./DiffHunk";
import { Gap } from "./Gap";
import { Opened } from "./Opened";
import { Loose } from "./comment/Loose";
import { gapsOf, opening } from "./gaps";
import { useLineSelection } from "./useLineSelection";
import type { Opened as OpenedRange } from "@/hooks/useOpened";
import type { Gap as GapRange, Opening } from "./gaps";
import type { DiffActions } from "@/hooks/useComments";
import type { DiffView } from "@/hooks/useDiffView";
import type { CommentView, FileDiff, FileView } from "@/api";

/** The code itself, with the session's line notes beside the lines they are
 * about and the reviewer's comments under them.
 *
 * A file arrives as the hunks git printed and the gaps between them. The gaps
 * are the part nobody asked for yet: they draw as one band with the controls
 * that open them, and what comes back sits in the reading order it has in the
 * file, above or below whatever is still closed. */
export function Diff({
  diff,
  file,
  view,
  comments,
  actions,
  excerpt = false,
}: DiffProps) {
  const { opened, open } = useOpened(file.path);

  // One selection per file: the reader writes one comment at a time, and a
  // drag started here has no business reaching into the file below.
  const select = useLineSelection();

  // Once per file and per stretch opened, not on every render: a drag across
  // the gutter renders the diff at each line it crosses.
  const widest = useMemo(() => longest(diff, opened), [diff, opened]);

  // Pending comments on the file as a whole, or outdated by a later push:
  // no line to sit under, and they go with the review all the same.
  const onFile = actions.looseOn(file.path).filter((one) => one.lines === null);

  if (diff.binary) {
    // Nothing to read line by line, so say that rather than show an empty pane
    // the reviewer would take for a loading failure.
    return (
      <>
        {onFile.map((one) => (
          <Loose key={one.id} one={one} actions={actions} />
        ))}
        <div className="diff nodiff px-6 py-6 font-sans text-sm text-ink-muted">
          Binary file — not shown
        </div>
      </>
    );
  }

  const commentary = {
    path: file.path,
    comments,
    actions,
    select,
  };

  const gaps = excerpt ? [] : gapsOf(diff);
  const last = diff.hunks.at(-1);

  const below =
    last && gaps.find((g) => g.from === last.newStart + last.newLines);

  const stretch = (range: OpenedRange, gap: GapRange) => (
    <Opened
      key={`open-${range.from}`}
      range={range}
      file={file}
      view={view}
      shift={gap.shift}
    />
  );

  // The stretch after the last hunk, which has no band of its own to hide in.
  const tail = below ? opening(below, opened) : null;

  // Only opened context after the last hunk can introduce a larger number.
  const tailEnd = tail?.above.at(-1)?.to ?? 0;

  const highest = Math.max(
    1,
    last ? last.oldStart + last.oldLines - 1 : 0,
    last ? last.newStart + last.newLines - 1 : 0,
    tailEnd,
    tailEnd ? tailEnd + (below?.shift ?? 0) : 0,
  );

  return (
    <div
      className={`diff @container overflow-x-auto font-mono text-xs leading-relaxed md:text-[0.8125rem]${excerpt ? " excerpt-scroll min-w-0 max-w-full focus-visible:outline-2 focus-visible:outline-highlight" : ""}`}
      tabIndex={excerpt ? 0 : undefined}
      role={excerpt ? "region" : undefined}
      aria-label={excerpt ? `Code excerpt for ${file.path}` : undefined}
      style={
        {
          "--longest-line": widest,
          "--line-number-width": `${String(highest).length}ch`,
        } as React.CSSProperties
      }
    >
      {/* One wrapper as wide as the longest line, so everything between the
          lines, down to a pending comment on the whole file, has room to
          stay in view as the code scrolls. */}
      <div className="spans">
        {onFile.map((one) => (
          <Loose key={one.id} one={one} actions={actions} />
        ))}
        {diff.hunks.map((hunk, i) => {
          // The gap above this hunk: the leading one for the first hunk, and the
          // one between neighbours after that.
          const gap = gaps.find((g) => g.to === hunk.newStart - 1);
          const { above, closed } = gap ? opening(gap, opened) : empty;

          // Still closed and reaching down to this hunk, so its controls belong
          // in the hunk's own band rather than in a second one right above it.
          const joined = closed !== null && closed.to === gap?.to;

          return (
            <div key={i}>
              {gap && (
                <>
                  {above
                    .filter((range) => !closed || range.to < closed.from)
                    .map((range) => stretch(range, gap))}

                  {closed && !joined && <Gap gap={closed} onOpen={open} />}

                  {above
                    .filter(
                      (range) => closed !== null && range.from > closed.to,
                    )
                    .map((range) => stretch(range, gap))}
                </>
              )}

              <DiffHunk
                hunk={hunk}
                file={file}
                view={view}
                commentary={commentary}
                gap={
                  joined && closed ? { gap: closed, onOpen: open } : undefined
                }
              />
            </div>
          );
        })}

        {below && tail && (
          <>
            {tail.above.map((range) => stretch(range, below))}
            {tail.closed && <Gap gap={tail.closed} onOpen={open} />}
          </>
        )}
      </div>
    </div>
  );
}

/** The longest line the pane can draw, in characters, with tabs at the width
 * the browser gives them: what every row is stretched to, so a short line's
 * tint does not stop at the edge of the pane while a long one scrolls on. */
function longest(diff: FileDiff, opened: OpenedRange[]): number {
  const lines = [
    ...diff.hunks.flatMap((hunk) => hunk.lines.map((line) => line.content)),
    ...opened.flatMap((range) => range.lines),
  ];

  // A fold rather than a spread: a file of a hundred thousand lines is more
  // arguments than a call takes.
  return lines.reduce((most, line) => Math.max(most, columns(line)), 0);
}

/** How many columns a line takes, with each tab running to the next stop. */
function columns(line: string): number {
  let at = 0;

  for (const c of line) at = c === "\t" ? at + TAB - (at % TAB) : at + 1;

  return at;
}

/** The browser's default `tab-size`, which the diff does not change. */
const TAB = 8;

/** A hunk with no gap above it: nothing opened, nothing left closed. */
const empty: Opening<OpenedRange> = { above: [], closed: null };

type DiffProps = {
  excerpt?: boolean;
  diff: FileDiff;
  file: FileView;
  view: DiffView;
  comments: CommentView[];
  actions: DiffActions;
};
