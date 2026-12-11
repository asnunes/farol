import { Opened } from "./Opened";
import type { Opened as OpenedRange } from "@/hooks/useOpened";
import type { DiffView } from "@/hooks/useDiffView";
import type { FileView } from "@/api";

export function OpenedRanges({ ranges, file, view, shift }: OpenedRangesProps) {
  return ranges.map((range) => (
    <Opened
      key={`open-${range.from}`}
      range={range}
      file={file}
      view={view}
      shift={shift}
    />
  ));
}

type OpenedRangesProps = {
  ranges: OpenedRange[];
  file: FileView;
  view: DiffView;
  shift: number;
};
