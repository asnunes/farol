import { useMemo } from "react";
import { useHighlight } from "@/hooks/useHighlight";
import { changedRanges, type Range } from "./intraline";
import { colourWindow, type HunkText, type HunkWindow } from "./hunkWindows";
import { SplitLines } from "./SplitLines";
import { UnifiedLines } from "./UnifiedLines";
import type { Commentary } from "./line";
import type { DiffView } from "@/hooks/useDiffView";
import type { FileView, Hunk } from "@/api";

export function HunkContents({
  hunk,
  file,
  view,
  commentary,
  window,
  text,
}: HunkContentsProps) {
  const tokenize = useHighlight(file.path);

  const coloured = useMemo(
    () => (tokenize ? colourWindow(text, window.indices, tokenize) : null),
    [text, window, tokenize],
  );

  const marks = useMemo(() => {
    const found: (Range[] | undefined)[] = [];
    const handled = new Set<number>();

    for (const index of window.indices) {
      const pair = text.pairs.get(index);

      if (!pair || handled.has(pair[0])) continue;
      handled.add(pair[0]);

      const changed = changedRanges(
        hunk.lines[pair[0]].content,
        hunk.lines[pair[1]].content,
      );

      if (changed) {
        found[pair[0]] = changed.before;
        found[pair[1]] = changed.after;
      }
    }

    return found;
  }, [hunk, window, text]);

  return view === "split" ? (
    <SplitLines
      hunk={hunk}
      file={file}
      coloured={coloured}
      marks={marks}
      commentary={commentary}
      rows={window.rows}
    />
  ) : (
    <UnifiedLines
      hunk={hunk}
      file={file}
      coloured={coloured}
      marks={marks}
      commentary={commentary}
      indices={window.indices}
    />
  );
}

type HunkContentsProps = {
  hunk: Hunk;
  file: FileView;
  view: DiffView;
  commentary: Commentary;
  window: HunkWindow;
  text: HunkText;
};
