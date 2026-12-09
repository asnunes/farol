import { queryKeys } from "@/lib/queryKeys";
import { useQuery } from "@tanstack/react-query";
import { ReadingGeneration } from "@/ReviewQueries";
import { api } from "@/api";
import { useContext, useEffect, useRef, useState } from "react";
import { usePageVisible } from "@/hooks/usePageVisible";
import { Button } from "@/components/ui/button";
import { Diff } from "@/review/diff/Diff";
import { FileHeader } from "@/review/FileHeader";
import { FileNote } from "@/review/FileNote";
import { Prose } from "@/review/Prose";
import { FileLenses } from "@/review/lenses/FileLenses";
import type { DiffActions, LensActions } from "@/hooks/useComments";
import type { DiffView } from "@/hooks/useDiffView";
import type { CitationView, CommentView, FileView, LensView } from "@/api";

/** One file on the long page: its header, the prose the session wrote about it,
 * and the diff. */
export function FileSection({
  file,
  view,
  onView,
  open,
  onToggleOpen,
  onToggleViewed,
  comments,
  commentActions,
  onCite,
  onSeen,
}: FileSectionProps) {
  const visible = usePageVisible();
  const gone = file.status === "deleted";
  const heavy = gone || file.additions + file.deletions > BIG;
  const [asked, setAsked] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const [reached, setReached] = useState(false);
  const generation = useContext(ReadingGeneration);

  const {
    data: diff,
    error,
    refetch,
    isFetching,
  } = useQuery({
    queryKey: queryKeys.file(generation, file.path),
    queryFn: ({ signal }) => api.file(file.path, signal),
    enabled: reached,
    gcTime: 0,
  });

  // Fetched as the reader gets near, a screenful ahead, so the code is there
  // by the time they arrive. A heavy file waits to be asked for by hand, and so
  // does a deleted one: the fact of the deletion is the whole of what it says,
  // and the rest is a screenful of red nobody needs to scroll past to learn it.
  useEffect(() => {
    const el = box.current;

    // A closed file is not worth fetching: it has been read, or the reader
    // folded it away.
    if (!el || !visible || !open || (heavy && !asked)) return;

    // No observer means no reason to hold anything back: it is a browser too
    // old to be running this, or a test.
    if (typeof IntersectionObserver === "undefined") {
      setReached(true);

      return;
    }

    const watching = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        watching.disconnect();
        setReached(true);
      },
      { root: el.closest(".pane"), rootMargin: "800px 0px" },
    );

    watching.observe(el);

    return () => watching.disconnect();
  }, [visible, open, heavy, asked]);

  return (
    <div
      ref={box}
      className="filesection"
      data-path={file.path}
      data-done={file.viewed ? "true" : undefined}
    >
      <FileHeader
        view={view}
        onView={onView}
        file={file}
        open={open}
        onToggleOpen={onToggleOpen}
        onToggleViewed={onToggleViewed}
        comments={comments}
      />

      {/* Drawn with the diff folded too: they are what lets it stay folded. */}
      <FileLenses
        file={file}
        open={open}
        onToggleOpen={onToggleOpen}
        onCite={onCite}
        onSeen={onSeen}
        comments={commentActions}
      />

      {!open ? null : (
        <>
          {file.note && (
            <FileNote>
              <Prose className="min-w-0 flex-1">{file.note}</Prose>
            </FileNote>
          )}

          {heavy && !asked ? (
            <div className="heavy px-6 py-6 font-sans text-sm text-ink-muted">
              {gone
                ? "File deleted."
                : `${file.additions + file.deletions} changed lines.`}{" "}
              <Button
                variant="link"
                size="xs"
                className="px-0 text-highlight"
                onClick={() => setAsked(true)}
              >
                {gone
                  ? `Show the ${file.deletions} removed lines`
                  : "Load the diff"}
              </Button>
            </div>
          ) : error && !isFetching ? (
            <div
              role="alert"
              className="broken px-6 py-6 font-sans text-sm text-ink-muted"
            >
              <span className="font-mono text-ink-muted">{error.message}</span>{" "}
              <Button
                variant="link"
                size="xs"
                className="px-0 text-highlight"
                onClick={() => void refetch()}
              >
                Try again
              </Button>
            </div>
          ) : diff ? (
            <Diff
              diff={diff}
              file={file}
              view={view}
              comments={comments}
              actions={commentActions}
            />
          ) : (
            <div className="loading px-6 py-6 font-mono text-sm text-ink-muted">
              Loading diff…
            </div>
          )}
        </>
      )}
    </div>
  );
}

/** Past this many changed lines a file is not drawn until it is asked for.
 *
 * Not a memory limit but a reading one: nobody scrolls through two thousand
 * lines of a generated file, and drawing them costs everyone below it. */
const BIG = 500;

type FileSectionProps = {
  file: FileView;
  view: DiffView;
  onView: (view: DiffView) => void;
  open: boolean;
  onToggleOpen: () => void;
  onToggleViewed: () => void;
  /** This file's comments, already narrowed: the number in the header and the
   * boxes under the lines are the same list. */
  comments: CommentView[];
  commentActions: DiffActions & LensActions;
  onCite: (citation: CitationView) => void;
  onSeen: (lens: LensView, seen: boolean) => void;
};
