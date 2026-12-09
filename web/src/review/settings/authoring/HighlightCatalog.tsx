import { HighlightCatalogRow } from "./HighlightCatalogRow";
import type { Configuration, ConfiguredHighlight } from "@/hooks/useAuthoring";

export function HighlightCatalog({
  configuration,
  saved,
  onEdit,
}: HighlightCatalogProps) {
  if (!configuration.highlights.length)
    return (
      <p className="py-10 text-sm text-ink-muted">
        Add a highlight to define an attention prompt and its initial
        presentation.
      </p>
    );

  return (
    <section className="highlight-catalog">
      <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-4 border-b border-rule pb-2 text-xs text-ink-muted sm:grid-cols-[minmax(0,1fr)_128px_100px_52px]">
        <span>Name</span>
        <span className="hidden sm:block">Code starts</span>
        <span className="hidden sm:block">Used by</span>
        <span aria-hidden="true" />
      </div>
      <ul className="divide-y divide-rule">
        {configuration.highlights.map((highlight) => (
          <HighlightCatalogRow
            key={highlight.id}
            highlight={highlight}
            lenses={configuration.lenses}
            saved={saved.find((item) => item.id === highlight.id)}
            onEdit={onEdit}
          />
        ))}
      </ul>
    </section>
  );
}

type HighlightCatalogProps = {
  configuration: Configuration;
  saved: ConfiguredHighlight[];
  onEdit: (id: string) => void;
};
