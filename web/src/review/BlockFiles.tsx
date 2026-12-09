import { Fragment, type MouseEvent, type RefObject } from "react";
import { FilesDisclosure } from "./FilesDisclosure";
import { FileSection } from "./FileSection";
import { DriftedThreads } from "./DriftedThreads";
import { scrollToLens } from "@/lib/scroll";
import type { BlockView, CitationView, CommentView, LensView } from "@/api";
import type { CommentActions } from "@/hooks/useComments";
import type { DiffView } from "@/hooks/useDiffView";
import type { OpenFiles } from "@/hooks/useOpenFiles";

export function BlockFiles({
  block,
  view,
  onView,
  files,
  comments,
  drifted,
  sourceLink,
  onCite,
  onSeen,
  onToggleViewed,
}: BlockFilesProps) {
  function backToBehavior(event: MouseEvent<HTMLButtonElement>) {
    const disclosure = event.currentTarget.closest("details");
    if (disclosure) disclosure.open = false;
    const key =
      sourceLink.current?.closest<HTMLElement>("[data-lens-key]")?.dataset
        .lensKey ?? block.lenses[0]?.key;
    if (key) scrollToLens(key);
  }

  return (
    <div className="block-files">
      <FilesDisclosure
        title="Files in this block"
        label={`Files in ${block.title}`}
        seen={block.viewedFiles}
        total={block.totalFiles}
        className="source-group"
      >
        <div className="mt-2 overflow-hidden rounded border border-rule">
          {block.files.map((file) => (
            <Fragment key={file.path}>
              <FileSection
                file={file}
                view={view}
                onView={onView}
                open={files.isOpen(file)}
                onToggleOpen={() => files.set(file, !files.isOpen(file))}
                onToggleViewed={() => onToggleViewed(file.path, !file.viewed)}
                comments={comments.on(file.path)}
                commentActions={comments}
                onCite={onCite}
                onSeen={onSeen}
              />
              <DriftedThreads
                threads={drifted.get(file.path) ?? []}
                actions={comments}
              />
            </Fragment>
          ))}
          <button
            className="px-4 py-2 font-sans text-xs text-highlight md:px-6"
            onClick={backToBehavior}
          >
            Back to behavior
          </button>
        </div>
      </FilesDisclosure>
    </div>
  );
}

type BlockFilesProps = {
  block: BlockView;
  view: DiffView;
  onView: (view: DiffView) => void;
  files: Pick<OpenFiles, "isOpen" | "set">;
  comments: CommentActions;
  drifted: Map<string, CommentView[]>;
  sourceLink: RefObject<HTMLElement | null>;
  onCite: (citation: CitationView) => void;
  onSeen: (lens: LensView, seen: boolean) => void;
  onToggleViewed: (path: string, viewed: boolean) => void;
};
