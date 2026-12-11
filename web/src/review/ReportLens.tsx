import { LensState } from "./lenses/LensState";
import { SeenBox } from "./lenses/SeenBox";
import { ClearSeenMark } from "./lenses/ClearSeenMark";
import { ReportText } from "./ReportText";
import { ProseThreads } from "./ProseThreads";
import type { CitationView, LensView } from "@/api";
import type { LensActions } from "@/hooks/useComments";

export function ReportLens({
  lens,
  comments,
  onCite,
  onSeen,
}: ReportLensProps) {
  return (
    <section
      className="report-lens mt-5"
      data-lens={lens.id}
      data-lens-key={lens.key}
      data-place
      data-done={lens.seen ? "true" : undefined}
    >
      <div className="flex items-center gap-3">
        <SeenBox lens={lens} onSeen={onSeen} />
        <h3 className="font-sans text-sm font-semibold text-ink">
          {lens.title}
        </h3>
        <LensState lens={lens} />
      </div>
      <div className="pl-7">
        <div className="mt-2 min-w-0 font-serif text-[0.9375rem] leading-relaxed text-ink-soft">
          <ReportText lens={lens} onCite={onCite} />
          <ClearSeenMark
            lens={lens}
            onSeen={onSeen}
            className="mt-2 font-sans text-xs text-ink-muted underline"
          />
        </div>
        <ProseThreads
          about={lens.target ? { lens: lens.id, target: lens.target } : null}
          label={`Discuss ${lens.title} with AI`}
          threads={comments.onLens(lens.key)}
          actions={comments}
        />
      </div>
    </section>
  );
}

type ReportLensProps = {
  lens: LensView;
  comments: LensActions;
  onCite: (citation: CitationView) => void;
  onSeen: (lens: LensView, seen: boolean) => void;
};
