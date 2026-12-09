import { ArrowUpRight, ScanSearch, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import type { ConfiguredHighlight, ConfiguredLens } from "@/hooks/useAuthoring";

export function HighlightEditor({
  highlight,
  lenses,
  idLabel,
  onChange,
  onDelete,
  onLens,
}: HighlightEditorProps) {
  const usedBy = lenses.filter((lens) =>
    lens.highlights.some((selection) => selection.highlightId === highlight.id),
  );

  return (
    <div className="highlight-editor min-w-0">
      <code className="mb-5 block text-xs text-ink-muted">{idLabel}</code>
      <label className="flex flex-col gap-1.5 text-xs text-ink-muted">
        Name
        <Input
          value={highlight.title}
          placeholder="Highlight name"
          onChange={(event) =>
            onChange({ ...highlight, title: event.target.value })
          }
        />
      </label>
      <label className="mt-5 flex flex-col gap-1.5 text-xs text-ink-muted">
        Global prompt
        <Textarea
          rows={5}
          className="min-h-32 resize-y text-sm leading-relaxed"
          value={highlight.prompt}
          placeholder="When should the agent use this highlight, and what should it explain?"
          onChange={(event) =>
            onChange({ ...highlight, prompt: event.target.value })
          }
        />
      </label>
      <div className="mt-6">
        <h3 className="text-sm font-semibold text-ink">Initial code state</h3>
        <p className="mt-1 mb-3 text-xs text-ink-muted">
          Applies everywhere this highlight is selected.
        </p>
        <ToggleGroup
          type="single"
          value={highlight.collapsed ? "collapsed" : "expanded"}
          onValueChange={(value) => {
            if (value)
              onChange({ ...highlight, collapsed: value === "collapsed" });
          }}
          aria-label="Initial code state"
          className="w-fit rounded-md border border-rule p-1"
        >
          <ToggleGroupItem
            value="expanded"
            className="h-8 px-4 text-xs data-[state=on]:bg-sunken data-[state=on]:text-ink"
          >
            Expanded
          </ToggleGroupItem>
          <ToggleGroupItem
            value="collapsed"
            className="h-8 px-4 text-xs data-[state=on]:bg-sunken data-[state=on]:text-ink"
          >
            Collapsed
          </ToggleGroupItem>
        </ToggleGroup>
      </div>
      <div className="mt-7 border-t border-rule pt-4">
        <h3 className="text-sm font-semibold text-ink">Selected by</h3>
        <div className="mt-2 flex flex-col items-start gap-1">
          {usedBy.map((lens) => (
            <button
              key={lens.id}
              className="flex items-center gap-2 rounded py-1 text-sm text-ink-muted hover:text-highlight"
              onClick={() => onLens(lens.id)}
            >
              <ScanSearch className="size-3.5" />
              {lens.title}
              <ArrowUpRight className="size-3" />
              {!lens.enabled && <span className="text-xs">Disabled</span>}
            </button>
          ))}
          {!usedBy.length && (
            <p className="text-sm text-ink-muted">
              No lens selects this highlight yet.
            </p>
          )}
        </div>
      </div>
      <div className="mt-7 flex items-center justify-between gap-3">
        <Button
          variant="ghost"
          size="sm"
          className="-ml-3 text-ink-muted hover:text-del-ink"
          disabled={usedBy.length > 0}
          onClick={onDelete}
        >
          <Trash2 className="size-3.5" />
          Delete highlight
        </Button>
      </div>
      {usedBy.length > 0 && (
        <p className="mt-2 text-xs text-ink-muted">
          Remove its lens selections before deleting this highlight.
        </p>
      )}
    </div>
  );
}

type HighlightEditorProps = {
  highlight: ConfiguredHighlight;
  lenses: ConfiguredLens[];
  idLabel: string;
  onChange: (highlight: ConfiguredHighlight) => void;
  onDelete: () => void;
  onLens: (id: string) => void;
};
