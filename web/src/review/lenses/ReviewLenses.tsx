import { LensSection } from "@/review/lenses/LensSection";
import type { LensActions } from "@/hooks/useComments";
import type { OpenLenses } from "@/hooks/useOpenLenses";
import type { CitationView, LensView } from "@/api";

/** The pull request's lenses, before the first block: what the change is,
 * where its risk is and what was checked, read before any code. */
export function ReviewLenses({
  lenses,
  onCite,
  onSeen,
  comments,
  folds,
}: ReviewLensesProps) {
  if (lenses.length === 0) return null;

  return (
    <div className="review-lenses">
      <div className="kicker border-b border-rule bg-surface px-4 py-3 font-mono text-[0.6875rem] tracking-wide text-ink-muted uppercase md:px-6">
        pull request
      </div>
      {lenses.map((lens) => (
        <LensSection
          key={lens.id}
          lens={lens}
          onCite={onCite}
          onSeen={onSeen}
          comments={comments}
          folds={folds}
        />
      ))}
    </div>
  );
}

type ReviewLensesProps = {
  lenses: LensView[];
  onCite: (citation: CitationView) => void;
  onSeen: (lens: LensView, seen: boolean) => void;
  comments: LensActions;
  folds: OpenLenses;
};
