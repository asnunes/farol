import { Button } from "@/components/ui/button";
import type { ConfiguredHighlight, ConfiguredLens } from "@/hooks/useAuthoring";

export function HighlightCatalogRow({
  highlight,
  lenses,
  saved,
  onEdit,
}: HighlightCatalogRowProps) {
  const usedBy = lenses.filter((lens) =>
    lens.highlights.some((selection) => selection.highlightId === highlight.id),
  );

  const usage = usedBy.length === 1 ? "1 lens" : `${usedBy.length} lenses`;
  const changed = JSON.stringify(highlight) !== JSON.stringify(saved);

  return (
    <li className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-4 py-4 sm:grid-cols-[minmax(0,1fr)_128px_100px_52px]">
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <span className="text-sm font-medium text-ink">
            {highlight.title || "New highlight"}
          </span>
          {changed && (
            <span className="text-[0.6875rem] text-highlight">Unsaved</span>
          )}
        </div>
        <p className="mt-1 line-clamp-2 max-w-[56ch] text-xs leading-relaxed text-ink-muted">
          {highlight.prompt || "Prompt required"}
        </p>
        <p className="mt-1 text-xs text-ink-muted sm:hidden">
          Starts {highlight.collapsed ? "collapsed" : "expanded"} · {usage}
        </p>
      </div>
      <span className="hidden text-xs text-ink-muted sm:block">
        {highlight.collapsed ? "Collapsed" : "Expanded"}
      </span>
      <span
        className="hidden text-xs text-ink-muted sm:block"
        title={usedBy.map((lens) => lens.title).join(", ")}
      >
        {usage}
      </span>
      <Button
        size="xs"
        variant="outline"
        aria-label={`Edit ${highlight.title || "new highlight"}`}
        onClick={() => onEdit(highlight.id)}
      >
        Edit
      </Button>
    </li>
  );
}

type HighlightCatalogRowProps = {
  highlight: ConfiguredHighlight;
  lenses: ConfiguredLens[];
  saved?: ConfiguredHighlight;
  onEdit: (id: string) => void;
};
