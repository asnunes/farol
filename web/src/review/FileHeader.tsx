import { ViewToggle } from "./ViewToggle";
import type { DiffView } from "@/hooks/useDiffView";
import { ChevronDown, ChevronRight, MessageSquare } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { CopyPath } from "@/review/CopyPath";
import { FileStatusIcon, statusName } from "@/review/FileStatusIcon";
import { speaksAbout } from "@/review/lenses/FileLenses";
import { splitPath } from "@/lib/path";
import type { CommentView, FileView } from "@/api";

/** The file being read: the tick on the left, the path, the churn on the right.
 *
 * Sticks to the top of the pane while the file scrolls under it, so marking a
 * file read never means scrolling back up to find the box. The block band above
 * it does not stick: it is read once, at the start of the block, and pinning it
 * would spend the top of the screen on prose the reader has already finished. */
export function FileHeader({
  file,
  view,
  onView,
  open,
  onToggleOpen,
  onToggleViewed,
  comments,
}: FileHeaderProps) {
  const { dir, name } = splitPath(file.path);
  const unanswered = comments.length;

  return (
    <div className="filehead sticky top-0 z-10 flex items-center justify-between gap-2 border-b border-rule bg-surface px-4 py-2 md:gap-4 md:px-6 md:py-2.5">
      <div className="left flex min-w-0 items-center gap-2 md:gap-3">
        {/* A file with lenses opens its code from under them, where the reader
            is when they decide to. Once read, it folds whole, and opens from
            here again. */}
        {(!speaksAbout(file) || file.viewed) && (
          <Button
            variant="ghost"
            size="icon-xs"
            className="fold size-5 text-faint hover:bg-transparent hover:text-ink"
            aria-expanded={open}
            aria-label={open ? "Collapse this file" : "Expand this file"}
            title={open ? "Collapse this file" : "Expand this file"}
            onClick={onToggleOpen}
          >
            {open ? (
              <ChevronDown className="size-3.5" aria-hidden="true" />
            ) : (
              <ChevronRight className="size-3.5" aria-hidden="true" />
            )}
          </Button>
        )}

        {/* A checkbox, and built as one: it was a button pretending, with
            `aria-pressed` where a screen reader expects a checked state. */}
        <Checkbox
          className="markbox size-5 border-rule-strong hover:border-highlight data-[state=checked]:border-highlight data-[state=checked]:bg-highlight data-[state=checked]:text-surface"
          checked={file.viewed}
          disabled={file.covered}
          onCheckedChange={onToggleViewed}
          aria-label="Mark as seen"
          title={
            file.covered
              ? "Seen through its block's lenses"
              : "Mark as seen — key ;"
          }
        />

        <span title={statusName(file.status)} className="flex">
          <FileStatusIcon status={file.status} className="size-4" />
        </span>

        <div className="path truncate font-mono text-sm font-semibold text-ink">
          <span className="dir font-normal text-ink-muted">{dir}</span>
          {name}
        </div>

        {/* Keyed by path so moving to another file cannot inherit the tick from
            the one before it. */}
        <CopyPath key={file.path} path={file.path} />
      </div>

      <div className="right flex shrink-0 items-center gap-3 md:gap-4">
        {/* Marking a file read folds it away. Without this the questions still
            waiting for an answer would fold away with it. */}
        {unanswered > 0 && (
          <span
            className="open flex items-center gap-1 font-mono text-xs text-comment-ink"
            title={`${unanswered} comment${unanswered > 1 ? "s" : ""} still open`}
          >
            <MessageSquare className="size-3.5" aria-hidden="true" />
            {unanswered}
          </span>
        )}

        <div className="churn font-mono text-xs">
          <span className="a text-add-ink">+{file.additions}</span>{" "}
          <span className="d text-del-ink">−{file.deletions}</span>
        </div>
        {open && <ViewToggle view={view} onChange={onView} />}
      </div>
    </div>
  );
}

type FileHeaderProps = {
  view: DiffView;
  onView: (view: DiffView) => void;
  file: FileView;
  open: boolean;
  onToggleOpen: () => void;
  onToggleViewed: () => void;
  comments: CommentView[];
};
