import { ArrowUpRight, ChevronDown, ChevronRight } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ViewToggle } from "./ViewToggle";
import type { CitationView } from "@/api";
import type { ReferenceView } from "@/wire/ReferenceView";
import type { DiffView } from "@/hooks/useDiffView";

export function PassageHeader({
  reference,
  expanded,
  onToggle,
  view,
  onView,
  onOpenFile,
}: PassageHeaderProps) {
  const target = reference.target;

  return (
    <div className="flex min-w-0 items-center gap-2 border-y border-rule bg-sunken px-2 py-1 text-xs text-ink-muted">
      <Button
        variant="ghost"
        size="icon-xs"
        className="size-5 shrink-0"
        aria-expanded={expanded}
        aria-label={expanded ? "Collapse reference" : "Expand reference"}
        onClick={onToggle}
      >
        {expanded ? (
          <ChevronDown className="size-3.5" />
        ) : (
          <ChevronRight className="size-3.5" />
        )}
      </Button>
      <button
        className="flex min-w-0 items-center gap-1 font-mono hover:text-ink"
        title="Open full file diff"
        onClick={(event) =>
          onOpenFile(
            target.path,
            event.currentTarget,
            target.kind === "lines"
              ? { ...target, text: reference.id }
              : undefined,
          )
        }
      >
        <span className="truncate">{target.path}</span>
        {target.kind === "lines" && (
          <span className="shrink-0">
            · {target.from}–{target.to}
            {target.side === "old" ? " (old)" : ""}
          </span>
        )}
        <ArrowUpRight className="size-3" />
      </button>
      {target.kind === "lines" && reference.display === "excerpt" && (
        <div className="ml-auto shrink-0">
          <ViewToggle view={view} onChange={onView} />
        </div>
      )}
    </div>
  );
}

type PassageHeaderProps = {
  reference: ReferenceView;
  expanded: boolean;
  onToggle: () => void;
  view: DiffView;
  onView: (view: DiffView) => void;
  onOpenFile: (
    path: string,
    origin: HTMLElement,
    citation?: CitationView,
  ) => void;
};
