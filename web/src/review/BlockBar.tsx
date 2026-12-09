import { Prose } from "@/review/Prose";
import { cn } from "@/lib/utils";
import { ProseThreads } from "@/review/ProseThreads";
import type { BlockActions } from "@/hooks/useComments";
import type { BlockView } from "@/api";

/** The band above the diff: which block you are in and why it exists. */
export function BlockBar({ block, number, total, comments }: BlockBarProps) {
  return (
    <div
      data-block={block.slug}
      className={cn(
        "blockbar border-y border-rule bg-surface px-4 py-3 md:px-6 md:py-4",
        // Air between blocks, so one does not run into the file list of the
        // block before it. Not above the first: nothing precedes it.
        number > 1 && "mt-6 md:mt-10",
      )}
    >
      <div className="kicker font-mono text-[0.6875rem] tracking-wide text-ink-muted uppercase">
        block {number} of {total}
      </div>
      <h2 className="mt-1 font-sans text-lg font-semibold text-ink">
        {block.title}
      </h2>
      {block.context && (
        <Prose className="mt-2 max-w-[68ch] font-serif text-[0.9375rem] leading-relaxed text-ink-soft">
          {block.context}
        </Prose>
      )}
      <ProseThreads
        about={{ block: block.slug }}
        label="Thread on this block"
        threads={comments.onBlock(block.slug)}
        actions={comments}
      />
    </div>
  );
}

type BlockBarProps = {
  block: BlockView;
  number: number;
  total: number;
  comments: BlockActions;
};
