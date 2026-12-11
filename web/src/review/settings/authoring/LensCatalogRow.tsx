import { Switch } from "@/components/ui/switch";
import { Button } from "@/components/ui/button";
import type { ConfiguredLens, ConfiguredHighlight } from "@/hooks/useAuthoring";

export function LensCatalogRow({
  lens,
  highlights,
  saved,
  onEdit,
  onChange,
}: LensCatalogRowProps) {
  const names =
    lens.highlights
      .map(
        (selection) =>
          highlights.find((highlight) => highlight.id === selection.highlightId)
            ?.title ?? selection.highlightId,
      )
      .join(", ") || "—";

  const changed = JSON.stringify(lens) !== JSON.stringify(saved);

  return (
    <li className="grid grid-cols-[minmax(0,1fr)_auto_auto] items-center gap-4 py-3.5 sm:grid-cols-[minmax(0,1fr)_140px_112px_52px]">
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <span className="text-sm font-medium text-ink">
            {lens.title || "New lens"}
          </span>
          {changed && (
            <span className="text-[0.6875rem] text-highlight">Unsaved</span>
          )}
        </div>
        <p className="mt-1 line-clamp-1 max-w-[56ch] text-xs leading-relaxed text-ink-muted">
          {lens.prompt || "Prompt required"}
        </p>
        <p className="mt-1 text-xs text-ink-muted sm:hidden">
          {lens.enabled ? "Enabled" : "Disabled"} ·{" "}
          {names === "—" ? "No highlights" : names}
        </p>
      </div>
      <span className="hidden text-xs leading-relaxed text-ink-muted sm:block">
        {names}
      </span>
      <label className="flex items-center gap-2 text-xs text-ink-muted">
        <Switch
          checked={lens.enabled}
          onCheckedChange={(enabled) => onChange({ ...lens, enabled })}
          aria-label={`Enable ${lens.title || "new lens"}`}
        />
        <span className="sr-only sm:not-sr-only">
          {lens.enabled ? "Enabled" : "Disabled"}
        </span>
      </label>
      <Button
        size="xs"
        variant="outline"
        aria-label={`Edit ${lens.title || "new lens"}`}
        onClick={() => onEdit(lens.id)}
      >
        Edit
      </Button>
    </li>
  );
}

type LensCatalogRowProps = {
  lens: ConfiguredLens;
  highlights: ConfiguredHighlight[];
  saved?: ConfiguredLens;
  onEdit: (id: string) => void;
  onChange: (lens: ConfiguredLens) => void;
};
