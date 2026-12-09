import { PassageHeader } from "./PassageHeader";
import { createContext, useContext } from "react";
import { useQuery } from "@tanstack/react-query";
import { ReadingGeneration } from "@/ReviewQueries";
import { api, type CitationView, type ReviewView, readingOrder } from "@/api";
import { Diff } from "./diff/Diff";
import { excerpt } from "./excerpt";
import type { ReferenceView } from "@/wire/ReferenceView";
import type { DiffView } from "@/hooks/useDiffView";
import type { CommentActions } from "@/hooks/useComments";

export function Passage({ reference, expanded, onToggle }: PassageProps) {
  const context = useContext(PassageContext);
  const generation = useContext(ReadingGeneration);
  const target = reference.target;

  const file =
    context && readingOrder(context.review).find((f) => f.path === target.path);

  const { data, error } = useQuery({
    queryKey: ["excerpt", generation, target],
    queryFn: async () => {
      if (target.kind !== "lines")
        throw new Error("Excerpts need a line range.");

      return excerpt(await api.file(target.path), target, api.lines);
    },
    enabled:
      reference.display === "excerpt" &&
      expanded &&
      !reference.changed &&
      target.kind === "lines" &&
      !!file,
  });

  if (!context) return null;

  return (
    <div data-reference={reference.id} className="my-3 min-w-0 w-full">
      <PassageHeader
        reference={reference}
        expanded={expanded}
        onToggle={onToggle}
        view={context.view}
        onView={context.onView}
        onOpenFile={context.openFile}
      />
      {expanded && (
        <>
          {reference.changed ? (
            <p className="py-2 font-sans text-xs text-ink-muted">
              The code changed. Refresh the explanation before using this
              reference.
            </p>
          ) : (
            reference.highlight && (
              <p className="my-2 font-sans text-xs text-highlight">
                {reference.highlight.title}: {reference.highlight.reason}
              </p>
            )
          )}
          {error && (
            <p role="alert" className="py-2 font-sans text-xs text-del-ink">
              {error.message}
            </p>
          )}
          {!file && (
            <p className="py-2 text-xs text-ink-muted">
              This file is no longer in the review.
            </p>
          )}
          {reference.display === "excerpt" && data && file && (
            <Diff
              excerpt
              diff={data}
              file={file}
              view={context.view}
              comments={context.comments.on(file.path)}
              actions={context.comments}
            />
          )}
        </>
      )}
    </div>
  );
}

export const PassageContext = createContext<PassageContextProps | null>(null);

type PassageProps = {
  reference: ReferenceView;
  expanded: boolean;
  onToggle: () => void;
};

type PassageContextProps = {
  review: ReviewView;
  view: DiffView;
  onView: (view: DiffView) => void;
  comments: CommentActions;
  openFile: (
    path: string,
    origin: HTMLElement,
    citation?: CitationView,
  ) => void;
};
