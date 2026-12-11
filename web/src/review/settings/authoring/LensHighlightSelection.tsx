import { ArrowUpRight, FoldVertical, UnfoldVertical, Info } from "lucide-react";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { Checkbox } from "@/components/ui/checkbox";
import { Textarea } from "@/components/ui/textarea";
import type { ConfiguredLens, ConfiguredHighlight } from "@/hooks/useAuthoring";

export function LensHighlightSelection({
  lens,
  highlight,
  onChange,
  onHighlight,
}: LensHighlightSelectionProps) {
  const selection = lens.highlights.find(
    (item) => item.highlightId === highlight.id,
  );

  const labelId = `highlight-name-${highlight.id}`;

  function selectHighlight(selected: boolean) {
    onChange({
      ...lens,
      highlights: selected
        ? [
            ...lens.highlights,
            { highlightId: highlight.id, additionalPrompt: "" },
          ]
        : lens.highlights.filter((item) => item.highlightId !== highlight.id),
    });
  }

  return (
    <section className="py-3.5">
      <div className="flex items-center gap-2.5">
        <Checkbox
          aria-labelledby={labelId}
          checked={Boolean(selection)}
          onCheckedChange={(selected) => selectHighlight(selected === true)}
        />
        <span id={labelId} className="text-sm font-medium text-ink">
          {highlight.title || "New highlight"}
        </span>
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              aria-label={`Global prompt for ${highlight.title}`}
              className="text-ink-muted hover:text-ink"
            >
              <Info className="size-3.5" />
            </button>
          </TooltipTrigger>
          <TooltipContent sideOffset={8} className="max-w-sm leading-relaxed">
            {highlight.prompt || "Add a global prompt in Highlights."}
          </TooltipContent>
        </Tooltip>
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              aria-label={`${highlight.title} starts ${highlight.collapsed ? "collapsed" : "expanded"}`}
              className="ml-auto text-ink-muted hover:text-ink"
            >
              {highlight.collapsed ? (
                <FoldVertical className="size-4" />
              ) : (
                <UnfoldVertical className="size-4" />
              )}
            </button>
          </TooltipTrigger>
          <TooltipContent sideOffset={8}>
            Code starts {highlight.collapsed ? "collapsed" : "expanded"}. Set in
            the global highlight.
          </TooltipContent>
        </Tooltip>
        <button
          className="text-ink-muted hover:text-highlight"
          aria-label={`Edit ${highlight.title} globally`}
          title="Edit global definition"
          onClick={() => onHighlight(highlight.id)}
        >
          <ArrowUpRight className="size-3.5" />
        </button>
      </div>
      <div className="pl-6.5">
        {selection && (
          <details
            className="mt-2 text-xs text-ink-muted"
            open={(selection.additionalPrompt ?? "").trim() ? true : undefined}
          >
            <summary className="w-fit cursor-pointer hover:text-ink">
              Lens guidance
            </summary>
            <label className="mt-2 flex flex-col gap-1.5">
              <span className="sr-only">
                Additional prompt for {highlight.title}
              </span>
              <Textarea
                rows={2}
                className="min-h-16 resize-y text-sm"
                placeholder="Add to the global prompt for this lens…"
                value={selection.additionalPrompt ?? ""}
                onChange={(event) =>
                  onChange({
                    ...lens,
                    highlights: lens.highlights.map((item) =>
                      item.highlightId === highlight.id
                        ? { ...item, additionalPrompt: event.target.value }
                        : item,
                    ),
                  })
                }
              />
            </label>
          </details>
        )}
      </div>
    </section>
  );
}

type LensHighlightSelectionProps = {
  lens: ConfiguredLens;
  highlight: ConfiguredHighlight;
  onChange: (lens: ConfiguredLens) => void;
  onHighlight: (id: string) => void;
};
