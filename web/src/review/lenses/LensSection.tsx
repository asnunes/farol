import { ClearSeenMark } from "./ClearSeenMark";
import { ChevronDown, ChevronRight } from "lucide-react";
import { Button } from "@/components/ui/button";
import { LensState } from "@/review/lenses/LensState";
import { ReportText } from "@/review/ReportText";
import { SeenBox } from "@/review/lenses/SeenBox";
import { ProseThreads } from "@/review/ProseThreads";
import type { LensActions } from "@/hooks/useComments";
import type { OpenLenses } from "@/hooks/useOpenLenses";
import type { CitationView, LensView } from "@/api";

/** One lens of the pull request or of a block: open, in the flow of the
 * reading, and folded away with its chevron the way a file is. */
export function LensSection({
  lens,
  onCite,
  onSeen,
  comments,
  folds,
}: LensSectionProps) {
  // Seen folds it away, like a file marked read, unless the reader said
  // otherwise against the mark it has now.
  const open = folds.isOpen(lens.key, false);
  const setOpen = (next: boolean) => folds.set(lens.key, false, next);

  return (
    <section
      className="lens border-b border-rule bg-ground px-4 py-3 md:px-6"
      data-lens={lens.id}
      data-lens-key={lens.key}
      data-place
      data-done={lens.seen ? "true" : undefined}
    >
      <div className="flex items-center gap-2">
        <Button
          variant="ghost"
          size="icon-xs"
          className="size-5 text-faint hover:bg-transparent hover:text-ink"
          aria-expanded={open}
          aria-label={open ? `Collapse ${lens.title}` : `Expand ${lens.title}`}
          onClick={() => setOpen(!open)}
        >
          {open ? (
            <ChevronDown className="size-3.5" aria-hidden="true" />
          ) : (
            <ChevronRight className="size-3.5" aria-hidden="true" />
          )}
        </Button>
        <SeenBox lens={lens} onSeen={onSeen} />
        <h3
          className={`font-sans text-sm font-semibold ${lens.seen ? "text-ink-muted" : "text-ink"}`}
        >
          {lens.title}
        </h3>
        <LensState lens={lens} />
      </div>
      {open &&
        (lens.state === "missing" ? (
          <p className="mt-1 pl-7 font-sans text-sm text-ink-muted">
            Not written yet — written on the next map update.
          </p>
        ) : (
          <>
            <div className="mt-2 min-w-0 pl-7 font-serif text-sm leading-relaxed text-ink-soft">
              <ReportText lens={lens} onCite={onCite} />
            </div>
            <ClearSeenMark
              lens={lens}
              onSeen={onSeen}
              className="mt-2 pl-7 text-xs text-ink-muted underline"
            />
          </>
        ))}
      {/* Outside the fold: a lens folded away once seen, or not written yet,
          still shows its threads, so none is left drawn nowhere. A new one is
          started only on a lens open with something written. */}
      <div className="pl-7">
        <ProseThreads
          about={
            open && lens.target ? { lens: lens.id, target: lens.target } : null
          }
          label={`Thread on the ${lens.title} lens`}
          threads={comments.onLens(lens.key)}
          actions={comments}
        />
      </div>
    </section>
  );
}

type LensSectionProps = {
  lens: LensView;
  onCite: (citation: CitationView) => void;
  onSeen: (lens: LensView, seen: boolean) => void;
  folds: OpenLenses;
  comments: LensActions;
};
