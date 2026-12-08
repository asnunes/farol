import { Button } from "@/components/ui/button";
import type { Configuration, ConfiguredHighlight } from "@/hooks/useAuthoring";

export function HighlightCatalog({ configuration, saved, onEdit }: HighlightCatalogProps) {
  if (!configuration.highlights.length) return <p className="py-10 text-sm text-ink-muted">Add a highlight to define an attention prompt and its initial presentation.</p>;
  return <section className="highlight-catalog">
    <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 border-b border-rule pb-2 text-xs text-ink-muted sm:grid-cols-[minmax(0,1fr)_128px_100px_52px]">
      <span>Name</span><span className="hidden sm:block">Code starts</span><span className="hidden sm:block">Used by</span><span aria-hidden="true"/>
    </div>
    <ul className="divide-y divide-rule">
      {configuration.highlights.map(highlight => {
        const usedBy = configuration.lenses.filter(lens => lens.highlights.some(selection => selection.highlightId === highlight.id));
        const usage = usedBy.length === 1 ? "1 lens" : `${usedBy.length} lenses`;
        const changed = JSON.stringify(highlight) !== JSON.stringify(saved.find(item => item.id === highlight.id));
        return <li key={highlight.id} className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-4 py-4 sm:grid-cols-[minmax(0,1fr)_128px_100px_52px]">
          <div className="min-w-0">
            <div className="flex items-center gap-2"><span className="text-sm font-medium text-ink">{highlight.title || "New highlight"}</span>{changed && <span className="text-[0.6875rem] text-highlight">Unsaved</span>}</div>
            <p className="mt-1 line-clamp-2 max-w-[56ch] text-xs leading-relaxed text-ink-muted">{highlight.prompt || "Prompt required"}</p>
            <p className="mt-1 text-xs text-ink-muted sm:hidden">Starts {highlight.collapsed ? "collapsed" : "expanded"} · {usage}</p>
          </div>
          <span className="hidden text-xs text-ink-muted sm:block">{highlight.collapsed ? "Collapsed" : "Expanded"}</span>
          <span className="hidden text-xs text-ink-muted sm:block" title={usedBy.map(lens => lens.title).join(", ")}>{usage}</span>
          <Button size="xs" variant="outline" aria-label={`Edit ${highlight.title || "new highlight"}`} onClick={() => onEdit(highlight.id)}>Edit</Button>
        </li>;
      })}
    </ul>
  </section>;
}

type HighlightCatalogProps = { configuration: Configuration; saved: ConfiguredHighlight[]; onEdit: (id: string) => void };
