import { FileLens } from "./FileLens";
import { ChevronDown, ChevronRight } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { LensActions } from "@/hooks/useComments";
import type { CitationView, FileView, LensView } from "@/api";

/** A file's own lenses, under its header and before its diff, held to the file
 * by a rail under its name, with why the map puts the file in focus when it
 * does, and the way into the code after them: the lenses are read first, and
 * they are what lets the reader leave the code folded.
 *
 * No tick of their own. They are about the file, so the file's tick is the one
 * that says they were read, and marking it folds them away with the code. */
export function FileLenses({
  file,
  open,
  onToggleOpen,
  onCite,
  onSeen,
  comments,
}: FileLensesProps) {
  if (!speaksAbout(file) || (file.viewed && !open)) return null;

  return (
    <div className="file-lenses border-b border-rule bg-surface px-4 pt-0.5 pb-2 md:px-6">
      {file.highlights.map((reference, index) => (
        <div
          key={`${reference.id}-${index}`}
          className="py-2 text-xs text-highlight"
        >
          {reference.changed ? (
            "Highlight needs an updated explanation."
          ) : (
            <>
              <strong>{reference.highlight?.title}</strong>:{" "}
              {reference.highlight?.reason}
            </>
          )}
          {reference.target.kind === "lines" && (
            <button
              className="ml-2 underline"
              onClick={() => {
                if (reference.target.kind === "lines")
                  onCite({ ...reference.target, text: reference.id });
              }}
            >
              Lines {reference.target.from}–{reference.target.to}
            </button>
          )}
        </div>
      ))}
      {/* One rail for all of them, with a dot at each title: a timeline
          down the file, read top to bottom before the code. */}
      {file.lenses.length > 0 && (
        <div className="timeline border-l-2 border-rule-strong">
          {file.lenses.map((lens) => (
            <FileLens
              key={lens.id}
              lens={lens}
              onCite={onCite}
              onSeen={onSeen}
              comments={comments}
            />
          ))}
        </div>
      )}
      {!file.viewed && (
        <Button
          variant="ghost"
          size="xs"
          className="showcode mt-2 -ml-2 gap-1 font-sans text-xs text-ink-muted hover:bg-transparent hover:text-ink"
          aria-expanded={open}
          onClick={onToggleOpen}
        >
          {open ? (
            <ChevronDown className="size-3.5" aria-hidden="true" />
          ) : (
            <ChevronRight className="size-3.5" aria-hidden="true" />
          )}
          {open ? "Hide code" : "Show code"}
        </Button>
      )}
    </div>
  );
}

/** Whether a file has lenses to draw, which is also whether the way into its
 * code sits under them instead of on the header. */
export function speaksAbout(file: FileView): boolean {
  return file.lenses.length > 0 || file.highlights.length > 0;
}

type FileLensesProps = {
  file: FileView;
  open: boolean;
  onToggleOpen: () => void;
  onCite: (citation: CitationView) => void;
  onSeen: (lens: LensView, seen: boolean) => void;
  comments: LensActions;
};
