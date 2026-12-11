import { OpenedChunk } from "./OpenedChunk";
import { DiffWindow } from "./DiffWindow";
import { WINDOW_LINES } from "./hunkWindows";
import type { Opened as Range } from "@/hooks/useOpened";
import type { DiffView } from "@/hooks/useDiffView";
import type { FileView } from "@/api";

/** Lines the diff never printed, opened by the reader.
 *
 * They take no comment. GitHub's rule is that a review comment sits on a line
 * the diff reaches, and farol refuses one at writing time rather than letting
 * the host refuse it at sending time — so the gutter here is a number and
 * nothing else. Passing no commentary is what says so: the gutter draws no `+`
 * and starts no drag without one.
 *
 * The session's line notes do show. A note can be pinned anywhere in the file,
 * and one pinned outside the diff has been written and invisible until now. */
export function Opened({ range, file, view, shift }: OpenedProps) {
  const chunks = Array.from(
    { length: Math.ceil(range.lines.length / WINDOW_LINES) },
    (_, i) => i * WINDOW_LINES,
  );

  return chunks.map((from) => (
    <DiffWindow
      key={from}
      rows={Math.min(WINDOW_LINES, range.lines.length - from)}
      layout={view}
      spans={{
        new: [
          range.from + from,
          range.from + Math.min(from + WINDOW_LINES, range.lines.length) - 1,
        ],
        old: [
          range.from + from + shift,
          range.from +
            Math.min(from + WINDOW_LINES, range.lines.length) -
            1 +
            shift,
        ],
      }}
    >
      <OpenedChunk
        range={range}
        file={file}
        view={view}
        shift={shift}
        from={from}
      />
    </DiffWindow>
  ));
}

type OpenedProps = {
  range: Range;
  file: FileView;
  view: DiffView;
  /** Old number minus new number, constant across the gap this came from. */
  shift: number;
};
