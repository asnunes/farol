import { useState } from "react";
import { Eye, EyeOff } from "lucide-react";
import { Button } from "@/components/ui/button";
import { SeenBox } from "./SeenBox";
import { ClearSeenMark } from "./ClearSeenMark";
import { LensState } from "./LensState";
import { ReportText } from "@/review/ReportText";
import { ProseThreads } from "@/review/ProseThreads";
import type { LensActions } from "@/hooks/useComments";
import type { CitationView, LensView } from "@/api";

export function FileLens({ lens, onCite, onSeen, comments }: FileLensProps) {
  const [shown, setShown] = useState(true);

  return (
    <div
      className="file-lens relative pt-1.5 pl-3.5"
      data-lens={lens.id}
      data-lens-key={lens.key}
    >
      <div className="flex items-center gap-2">
        <SeenBox lens={lens} onSeen={onSeen} />
        <span
          aria-hidden="true"
          className="dot absolute top-3 -left-[5px] size-2 rounded-full bg-rule-strong"
        />
        <span className="font-mono text-[0.6875rem] tracking-wide text-ink-muted uppercase">
          {lens.title}
        </span>
        <LensState lens={lens} />
        <Button
          variant="ghost"
          size="icon-xs"
          className="ml-auto size-5 text-faint hover:bg-transparent hover:text-ink"
          aria-pressed={!shown}
          aria-label={shown ? `Hide ${lens.title}` : `Show ${lens.title}`}
          title={shown ? "Hide" : "Show"}
          onClick={() => setShown(!shown)}
        >
          {shown ? (
            <Eye className="size-3.5" aria-hidden="true" />
          ) : (
            <EyeOff className="size-3.5" aria-hidden="true" />
          )}
        </Button>
      </div>
      {shown && (
        <div className="font-serif text-sm leading-relaxed text-ink-soft">
          <ReportText lens={lens} onCite={onCite} />
        </div>
      )}
      <ClearSeenMark
        lens={lens}
        onSeen={onSeen}
        className="text-xs text-ink-muted underline"
      />
      <ProseThreads
        about={
          shown && lens.target ? { lens: lens.id, target: lens.target } : null
        }
        label={`Thread on the ${lens.title} lens`}
        threads={comments.onLens(lens.key)}
        actions={comments}
      />
    </div>
  );
}

type FileLensProps = {
  lens: LensView;
  onCite: (citation: CitationView) => void;
  onSeen: (lens: LensView, seen: boolean) => void;
  comments: LensActions;
};
