import { scrollToBlock } from "@/lib/scroll";
import { useEffect } from "react";
import {
  blockAt,
  lensAt,
  type FileView,
  type LensView,
  type ReviewView,
} from "@/api";

/** How the modifier is written on this machine, as the prefix it is: `⌘B` on a
 * Mac, `Ctrl+B` anywhere else. Spelled out by the key bar, the help and the
 * button's own tooltip. */
export const MOD =
  typeof navigator !== "undefined" && navigator.userAgent.includes("Mac")
    ? "⌘"
    : "Ctrl+";

/** The keyboard is the primary way through a review; the mouse is the fallback. */
export function useShortcuts({
  review,
  order,
  index,
  current,
  goTo,
  nextUnread,
  toggleViewed,
  toggleSeen,
  setHelpOpen,
  toggleSidebar,
  toggleActivity,
  paused = false,
}: Shortcuts) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // Settings covers the review, and a key pressed there is not meant for
      // the file underneath it.
      if (paused) return;
      // Above every guard below it: hiding the sidebar is chrome, not reading,
      // and the reader wants it while typing a comment as much as while moving
      // through files. It is also the one key here with a modifier, which is
      // what keeps it out of the way of a comment being written.
      if (
        (e.metaKey || e.ctrlKey) &&
        !e.altKey &&
        e.key.toLowerCase() === "b"
      ) {
        // Firefox opens its bookmarks sidebar on this, which is the wrong
        // sidebar.
        e.preventDefault();
        toggleSidebar();

        return;
      }
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const target = e.target as HTMLElement;

      if (target.tagName === "INPUT" || target.tagName === "TEXTAREA") return;
      // A focused button already answers to Enter, and pressing it would both
      // press the button and mark the file read. A row in the sidebar keeps
      // focus after it is clicked, and Space there means mark, as anywhere:
      // it lets go of the row first, so the press does not also click it.
      if (target.tagName === "BUTTON") {
        if (!(target.closest(".sidebar") && (e.key === " " || e.key === ";")))
          return;
        target.blur();
      }
      if (!review) return;

      const go = (i: number) => {
        const next = order[Math.max(0, Math.min(order.length - 1, i))];

        if (next) goTo(next.path);
      };

      // The letters are the short way, the arrows and Enter the obvious one.
      // Both are here because the reader who knows the keys and the reader who
      // is guessing are the same person on different days.
      switch (e.key) {
        case "j":
        case "ArrowDown":
          e.preventDefault();
          go(index + 1);
          break;
        case "k":
        case "ArrowUp":
          e.preventDefault();
          go(index - 1);
          break;
        case "n":
          nextUnread();
          break;
        case ";":
        case " ": {
          // Space scrolls by default, and it cannot do both.
          e.preventDefault();
          const here = lensAt(review, current);

          if (here) {
            if (here.lens.seen || here.lens.canMarkSeen)
              void toggleSeen(here.lens, !here.lens.seen);
            break;
          }
          const file = order[index];

          // A file read through its block's lenses has no tick to take back.
          if (file && !file.covered) void toggleViewed(file.path, !file.viewed);
          break;
        }
        // The page keys are left alone on purpose. They are the only way to
        // scroll a long file by the screenful, and the brackets already move
        // between blocks.
        case "[":
        case "]": {
          e.preventDefault();
          const here = blockAt(review, current);

          if (!here) break;
          const target = review.blocks[here.index + (e.key === "]" ? 1 : -1)];

          if (target?.lenses[0]) goTo(`lens:${target.lenses[0].key}`);
          else if (target?.files[0]) {
            goTo(target.files[0].path);
            scrollToBlock(target.slug);
          }
          break;
        }
        case "?":
          setHelpOpen((v) => !v);
          break;
        case ".":
          toggleActivity();
          break;
        case "Escape":
          setHelpOpen(() => false);
          break;
      }
    };

    window.addEventListener("keydown", onKey);

    return () => window.removeEventListener("keydown", onKey);
  }, [
    review,
    order,
    index,
    current,
    goTo,
    nextUnread,
    toggleViewed,
    toggleSeen,
    setHelpOpen,
    toggleSidebar,
    toggleActivity,
    paused,
  ]);
}

type Shortcuts = {
  review: ReviewView | null;
  order: Pick<FileView, "path" | "viewed" | "covered">[];
  index: number;
  current: string | null;
  goTo: (path: string) => void;
  /** Onward to the next file not yet read — shared with the progress count. */
  nextUnread: () => void;
  toggleViewed: (path: string, viewed: boolean) => Promise<unknown>;
  /** The same mark, on a pull request or block lens the reader is on. */
  toggleSeen: (lens: LensView, seen: boolean) => Promise<unknown>;
  setHelpOpen: (fn: (open: boolean) => boolean) => void;
  toggleSidebar: () => void;
  /** Open or close the agent activity box. */
  toggleActivity: () => void;
  /** Something covers the review, and the keys are not for it. */
  paused?: boolean;
};
