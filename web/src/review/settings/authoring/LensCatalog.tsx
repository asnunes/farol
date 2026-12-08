import { Switch } from "@/components/ui/switch";
import { Button } from "@/components/ui/button";
import { ScopeIndicator } from "./ScopeIndicator";
import { type Configuration, type ConfiguredLens } from "@/hooks/useAuthoring";

export function LensCatalog({ configuration, saved, onEdit, onChange }: LensCatalogProps) {
  if (!configuration.lenses.length) return <p className="py-10 text-sm text-ink-muted">Add a lens to define what the agent should explain.</p>;
  return <div className="lens-catalog flex flex-col gap-7">
    {(["pr", "block", "file"] as const).map(group => {
      const lenses = configuration.lenses.filter(lens => lens.group === group);
      if (!lenses.length) return null;
      return <section key={group}>
        <div className="grid grid-cols-[minmax(0,1fr)_auto_auto] items-end gap-4 border-b border-rule pb-2 sm:grid-cols-[minmax(0,1fr)_140px_112px_52px]">
          <h3 className="font-mono text-[0.6875rem] tracking-wide text-ink-muted uppercase"><ScopeIndicator group={group} /></h3>
          <span className="hidden text-xs text-ink-muted sm:block">Highlights</span>
          <span className="text-xs text-ink-muted">Status</span>
          <span aria-hidden="true"/>
        </div>
        <ul className="divide-y divide-rule">
          {lenses.map(lens => {
            const names = lens.highlights.map(selection => configuration.highlights.find(highlight => highlight.id === selection.highlightId)?.title ?? selection.highlightId).join(", ") || "—";
            const changed = JSON.stringify(lens) !== JSON.stringify(saved.find(item => item.id === lens.id));
            return <li key={lens.id} className="grid grid-cols-[minmax(0,1fr)_auto_auto] items-center gap-4 py-3.5 sm:grid-cols-[minmax(0,1fr)_140px_112px_52px]">
              <div className="min-w-0">
                <div className="flex items-center gap-2"><span className="text-sm font-medium text-ink">{lens.title || "New lens"}</span>{changed && <span className="text-[0.6875rem] text-highlight">Unsaved</span>}</div>
                <p className="mt-1 line-clamp-1 max-w-[56ch] text-xs leading-relaxed text-ink-muted">{lens.prompt || "Prompt required"}</p>
                <p className="mt-1 text-xs text-ink-muted sm:hidden">{lens.enabled ? "Enabled" : "Disabled"} · {names === "—" ? "No highlights" : names}</p>
              </div>
              <span className="hidden text-xs leading-relaxed text-ink-muted sm:block">{names}</span>
              <label className="flex items-center gap-2 text-xs text-ink-muted">
                <Switch checked={lens.enabled} onCheckedChange={enabled => onChange({ ...lens, enabled })} aria-label={`Enable ${lens.title || "new lens"}`} />
                <span className="sr-only sm:not-sr-only">{lens.enabled ? "Enabled" : "Disabled"}</span>
              </label>
              <Button size="xs" variant="outline" aria-label={`Edit ${lens.title || "new lens"}`} onClick={() => onEdit(lens.id)}>Edit</Button>
            </li>;
          })}
        </ul>
      </section>;
    })}
  </div>;
}

type LensCatalogProps = { configuration: Configuration; saved: ConfiguredLens[]; onEdit: (id: string) => void; onChange: (lens: ConfiguredLens) => void };
