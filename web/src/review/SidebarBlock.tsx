import { FilesDisclosure } from "./FilesDisclosure";
import { FileRow } from "./FileRow";
import { LensRow } from "./LensRow";
import { cn } from "@/lib/utils";
import type { CommentsOn } from "@/hooks/useComments";
import type { FileLabels } from "@/lib/path";
import type { BlockView, FileView, LensView } from "@/api";

export function SidebarBlock({
  block,
  label,
  comments,
  number,
  current,
  reading,
  onPick,
  onCheckFile,
  onCheckLens,
}: SidebarBlockProps) {
  // Read, not worked out: the rendered list is not what the block holds, and
  // counting it was how a block that renders nothing stayed unfinishable while
  // one that renders half its files reported done. Which file the reader is on
  // stays here, because the server has no way to know it.
  const state =
    block.viewedFiles === block.totalFiles
      ? "done"
      : reading
        ? "current"
        : "todo";

  return (
    <section className="blk mb-4 px-3" data-state={state}>
      <div className="blk-head flex items-center gap-2 px-2">
        <div
          aria-hidden="true"
          className={cn(
            "num grid size-5 shrink-0 place-items-center rounded-full font-mono text-[0.6875rem]",
            state === "done" && "bg-add-bg text-add-ink",
            state === "current" && "bg-highlight text-surface",
            state === "todo" && "bg-sunken text-ink-muted",
          )}
        >
          {state === "done" ? "✓" : number}
        </div>
        <div
          className={cn(
            "blk-title truncate font-sans text-[0.8125rem] font-semibold text-ink",
            state === "done" && "text-ink-muted",
          )}
        >
          {block.title}
        </div>
      </div>
      <ul className="blk-files mt-1">
        {block.lenses.map((lens) => (
          <LensRow
            key={lens.id}
            lens={lens}
            current={current}
            onPick={onPick}
            onCheck={onCheckLens}
          />
        ))}
      </ul>
      <div className="mt-2 px-2">
        <FilesDisclosure
          title="Files"
          label={`Files in ${block.title}`}
          seen={block.viewedFiles}
          total={block.totalFiles}
          className="sidebar-files"
        >
          <ul className="mt-2">
            {block.files.map((f) => (
              <FileRow
                key={f.path}
                file={f}
                label={label(f.path)}
                comments={comments(f.path).length}
                current={current}
                onPick={onPick}
                onCheck={() => onCheckFile(f)}
              />
            ))}
          </ul>
        </FilesDisclosure>
      </div>
    </section>
  );
}

type SidebarBlockProps = {
  block: BlockView;
  label: FileLabels;
  comments: CommentsOn;
  number: number;
  current: string | null;
  /** The reader is in this block, on one of its files or its lenses. */
  reading: boolean;
  onPick: (path: string) => void;
} & Checks;

/** Ticking a row from its mark, which flips the mark and changes nothing else. */
type Checks = {
  onCheckFile: (file: FileView) => void;
  onCheckLens: (lens: LensView) => void;
};
