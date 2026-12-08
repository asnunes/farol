import { ArrowUpRight, FoldVertical, UnfoldVertical, Info, Trash2 } from "lucide-react";
import { ScopeIndicator } from "./ScopeIndicator";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { Checkbox } from "@/components/ui/checkbox";
import { Switch } from "@/components/ui/switch";
import type { ConfiguredLens, ConfiguredHighlight, LensGroup } from "@/hooks/useAuthoring";

export function LensEditor({ lens, highlights, idLabel, onChange, onDelete, onHighlight }: LensEditorProps) {
  function selectHighlight(id: string, selected: boolean) {
    onChange({ ...lens, highlights: selected
      ? [...lens.highlights, { highlightId: id, additionalPrompt: "" }]
      : lens.highlights.filter(selection => selection.highlightId !== id) });
  }
  return <div className="lens-editor min-w-0">
    <div className="mb-5 flex flex-wrap items-center justify-between gap-3">
      <code className="text-xs text-ink-muted">{idLabel}</code>
      <label className="flex items-center gap-2 text-xs text-ink-muted">
        <Switch checked={lens.enabled} onCheckedChange={enabled => onChange({ ...lens, enabled })} aria-label="Enable lens" />
        Enabled
      </label>
    </div>
    <div className="grid gap-4 sm:grid-cols-[minmax(0,1fr)_180px]">
      <label className="flex flex-col gap-1.5 text-xs text-ink-muted">Name
        <Input value={lens.title} placeholder="Lens name" onChange={event => onChange({ ...lens, title: event.target.value })} />
      </label>
      <div className="flex flex-col gap-1.5 text-xs text-ink-muted">
        <div className="flex items-center gap-2"><label htmlFor="lens-scope">Scope</label><ScopeIndicator group={lens.group} iconOnly /></div>
        <select id="lens-scope" value={lens.group} onChange={event => onChange({ ...lens, group: event.target.value as LensGroup })}
          className="h-9 rounded-md border border-rule-strong bg-surface px-3 text-sm text-ink outline-offset-2 focus:outline-highlight">
          <option value="pr">Pull request</option><option value="block">Block</option><option value="file">File</option>
        </select>
      </div>
    </div>
    <label className="mt-5 flex flex-col gap-1.5 text-xs text-ink-muted">Lens prompt
      <Textarea rows={4} value={lens.prompt} placeholder="What should this lens help the reviewer understand?"
        className="min-h-28 resize-y text-sm leading-relaxed" onChange={event => onChange({ ...lens, prompt: event.target.value })} />
    </label>
    <div className="mt-7 mb-3 flex items-baseline justify-between gap-3">
      <h3 className="text-sm font-semibold text-ink">Highlights</h3>
      <Tooltip><TooltipTrigger asChild><button className="text-xs text-ink-muted hover:text-highlight" onClick={() => onHighlight(null)}>Manage ↗</button></TooltipTrigger><TooltipContent>Manage global highlight definitions shared by all lenses.</TooltipContent></Tooltip>
    </div>
    <div className="divide-y divide-rule border-y border-rule">
      {highlights.map(highlight => {
        const selection = lens.highlights.find(item => item.highlightId === highlight.id);
        const labelId = `highlight-name-${highlight.id}`;
        return <section key={highlight.id} className="py-3.5">
          <div className="flex items-center gap-2.5">
            <Checkbox aria-labelledby={labelId} checked={Boolean(selection)} onCheckedChange={selected => selectHighlight(highlight.id, selected === true)} />
            <span id={labelId} className="text-sm font-medium text-ink">{highlight.title || "New highlight"}</span>
            <Tooltip><TooltipTrigger asChild>
              <button type="button" aria-label={`Global prompt for ${highlight.title}`} className="text-ink-muted hover:text-ink"><Info className="size-3.5" /></button>
            </TooltipTrigger><TooltipContent sideOffset={8} className="max-w-sm leading-relaxed">{highlight.prompt || "Add a global prompt in Highlights."}</TooltipContent></Tooltip>
            <Tooltip><TooltipTrigger asChild>
              <button type="button" aria-label={`${highlight.title} starts ${highlight.collapsed ? "collapsed" : "expanded"}`} className="ml-auto text-ink-muted hover:text-ink">
                {highlight.collapsed ? <FoldVertical className="size-4" /> : <UnfoldVertical className="size-4" />}
              </button>
            </TooltipTrigger><TooltipContent sideOffset={8}>Code starts {highlight.collapsed ? "collapsed" : "expanded"}. Set in the global highlight.</TooltipContent></Tooltip>
            <button className="text-ink-muted hover:text-highlight" aria-label={`Edit ${highlight.title} globally`} title="Edit global definition" onClick={() => onHighlight(highlight.id)}><ArrowUpRight className="size-3.5" /></button>
          </div>
          <div className="pl-6.5">
            {selection && <details className="mt-2 text-xs text-ink-muted" open={(selection.additionalPrompt ?? "").trim() ? true : undefined}>
              <summary className="w-fit cursor-pointer hover:text-ink">Lens guidance</summary>
              <label className="mt-2 flex flex-col gap-1.5"><span className="sr-only">Additional prompt for {highlight.title}</span>
              <Textarea rows={2} className="min-h-16 resize-y text-sm" placeholder="Add to the global prompt for this lens…"
                value={selection.additionalPrompt ?? ""} onChange={event => onChange({ ...lens,
                  highlights: lens.highlights.map(item => item.highlightId === highlight.id ? { ...item, additionalPrompt: event.target.value } : item) })} />
            </label>
            </details>}
          </div>
        </section>;
      })}
      {!highlights.length && <p className="py-4 text-sm text-ink-muted">Create a global highlight to make it available here.</p>}
    </div>
    <div className="mt-5 flex items-center justify-between gap-3">
      <Button variant="ghost" size="sm" className="-ml-3 text-ink-muted hover:text-del-ink" onClick={onDelete}><Trash2 className="size-3.5" />Delete lens</Button>
    </div>
  </div>;
}

type LensEditorProps = {
  lens: ConfiguredLens;
  highlights: ConfiguredHighlight[];
  idLabel: string;
  onChange: (lens: ConfiguredLens) => void;
  onDelete: () => void;
  onHighlight: (id: string | null) => void;
};
