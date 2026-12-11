import { SidebarBlock } from "./SidebarBlock";
import { useMemo } from "react";
import { fileLabels } from "@/lib/path";
import { LensRow } from "./LensRow";
import { blockAt, readingOrder } from "@/api";
import type { CommentsOn } from "@/hooks/useComments";
import type { FileView, LensView, ReviewView } from "@/api";

/** Navigation only, deliberately: no prose here, or the reader would try to
 * read the map instead of the code.
 *
 * Beside the code where there is room for it, and above the code where there is
 * not — a column 19rem wide on a 390px screen leaves the diff a word per line.
 * Above, it is held to a third of the height: the point of opening it is to
 * reach a file, and a list that fills the screen has stopped being navigation
 * and become the page. It scrolls inside that third, and picking a file puts it
 * away, which is the composition's business and not this one's. */
export function Sidebar({
  review,
  comments,
  current,
  onPick,
  onCheckFile,
  onCheckLens,
}: SidebarProps) {
  // Over the sidebar as a whole, not per block: two files called `mod.rs` are
  // two rows to tell apart wherever they were grouped.
  const label = useMemo(
    () => fileLabels(readingOrder(review).map((f) => f.path)),
    [review],
  );

  const here = blockAt(review, current);

  return (
    <aside className="sidebar overflow-y-auto border-rule bg-surface py-3 max-md:max-h-[33dvh] max-md:border-b md:border-r">
      {review.lenses.length > 0 && (
        <section className="blk mb-4 px-3" data-state="lenses">
          <div className="blk-head flex items-center gap-2 px-2">
            <div className="blk-title truncate font-sans text-[0.8125rem] font-semibold text-ink">
              Pull request
            </div>
          </div>
          <ul className="blk-files mt-1">
            {review.lenses.map((lens) => (
              <LensRow
                key={lens.id}
                lens={lens}
                current={current}
                onPick={onPick}
                onCheck={onCheckLens}
              />
            ))}
          </ul>
        </section>
      )}
      {review.blocks.map((block, i) => (
        <SidebarBlock
          key={block.slug}
          block={block}
          label={label}
          comments={comments}
          number={i + 1}
          current={current}
          reading={here?.block.slug === block.slug}
          onPick={onPick}
          onCheckFile={onCheckFile}
          onCheckLens={onCheckLens}
        />
      ))}
    </aside>
  );
}

type SidebarProps = {
  review: ReviewView;
  /** A file's comments, from the one place they are grouped. */
  comments: CommentsOn;
  current: string | null;
  /** A file path, or `lens:<key>` for a lens row. */
  onPick: (place: string) => void;
} & Checks;

/** Ticking a row from its mark, which flips the mark and changes nothing else. */
type Checks = {
  onCheckFile: (file: FileView) => void;
  onCheckLens: (lens: LensView) => void;
};
