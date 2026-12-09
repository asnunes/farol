import { DiffHunk } from "./DiffHunk";
import { OpenedRanges } from "./OpenedRanges";
import { Gap } from "./Gap";
import { opening } from "./gaps";
import type { Opened } from "@/hooks/useOpened";
import type { Gap as GapRange, Range, Opening } from "./gaps";
import type { Commentary } from "./line";
import type { FileView, Hunk } from "@/api";
import type { DiffView } from "@/hooks/useDiffView";

export function DiffSection({
  hunk,
  gap,
  opened,
  file,
  view,
  commentary,
  onOpen,
}: DiffSectionProps) {
  const { above, closed } = gap ? opening(gap, opened) : empty;

  // A gap still touching its hunk shares the hunk's header and controls.
  const joined = closed !== null && closed.to === gap?.to;

  return (
    <div>
      {gap && (
        <>
          <OpenedRanges
            ranges={above.filter((range) => !closed || range.to < closed.from)}
            file={file}
            view={view}
            shift={gap.shift}
          />
          {closed && !joined && <Gap gap={closed} onOpen={onOpen} />}
          <OpenedRanges
            ranges={above.filter(
              (range) => closed !== null && range.from > closed.to,
            )}
            file={file}
            view={view}
            shift={gap.shift}
          />
        </>
      )}
      <DiffHunk
        hunk={hunk}
        file={file}
        view={view}
        commentary={commentary}
        gap={joined && closed ? { gap: closed, onOpen } : undefined}
      />
    </div>
  );
}

const empty: Opening<Opened> = { above: [], closed: null };

type DiffSectionProps = {
  hunk: Hunk;
  gap?: GapRange;
  opened: Opened[];
  file: FileView;
  view: DiffView;
  commentary: Commentary;
  onOpen: (range: Range) => Promise<void>;
};
