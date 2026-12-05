import { useEffect, useRef } from "react";
import { lensAt, lensPlace, readingOrder } from "@/api";
import { isSettling } from "@/lib/scroll";
import type { ReviewView } from "@/api";

/** Name the file the reader is on, from where the pane is scrolled.
 *
 * The file whose header last passed a line a quarter down the pane, which is
 * the one being worked on, and the first one on screen before any has.
 *
 * The pane keeps most of a screen of room under the last file, so every file
 * can be brought up to the line. Without that room the tail of the review
 * cannot reach it, and picking the last visible file instead makes the whole
 * last screenful report the same one: every file but the bottom one becomes
 * impossible to mark from the keyboard.
 *
 * Measured on scroll rather than watched with an observer: an observer reports
 * crossings, and neither end of the list produces one. */
export function useCurrentFile(
  pane: React.RefObject<HTMLElement | null>,
  onCurrent: (path: string) => void,
) {
  const onCurrentRef = useRef(onCurrent);
  onCurrentRef.current = onCurrent;

  useEffect(() => {
    const root = pane.current;
    if (!root) return;

    let queued = 0;
    const look = () => {
      if (isSettling()) return;
      const found = whereTheReaderIs(root);
      if (found) onCurrentRef.current(found);
    };
    const onScroll = () => {
      cancelAnimationFrame(queued);
      queued = requestAnimationFrame(look);
    };

    // A progress confirmation can arrive after a jump settles. Only a new
    // scroll should replace its selected destination with the viewport estimate.
    look();
    root.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      cancelAnimationFrame(queued);
      root.removeEventListener("scroll", onScroll);
    };
  }, [pane]);
}

function whereTheReaderIs(root: HTMLElement): string | null {
  const pane = root.getBoundingClientRect();
  const line = pane.top + pane.height * READING_LINE;

  // The pull request's and the blocks' lenses are places too, so the sidebar
  // and the mark key follow the reader onto them. A file's own lenses are not:
  // they sit under its header and belong to it.
  const visible = [...root.querySelectorAll<HTMLElement>(PLACES)]
    .map((el) => ({ el, box: el.getBoundingClientRect() }))
    .filter(({ box }) => box.bottom > pane.top && box.top < pane.bottom);
  if (!visible.length) return null;

  const passed = visible.filter(({ box }) => box.top <= line);
  const here = passed[passed.length - 1] ?? visible[0];

  return placeOf(here.el);
}

/** The next place after this one that is still to be read: a lens not seen
 * or a file not read, in the order they are drawn. What marking moves on to,
 * so the reader is never left on what they just finished, nor taken to
 * something they already have. */
export function unreadAfter(current: string | null, projected: ReviewView): string | null {
  const places = [...document.querySelectorAll<HTMLElement>(PLACES)];
  const at = places.findIndex((el) => placeOf(el) === current);
  if (at < 0) return null;
  const unreadFiles = new Set(readingOrder(projected).filter(file => !file.viewed).map(file => file.path));
  const next = places.slice(at + 1).find(el =>
    el.dataset.path !== undefined ? unreadFiles.has(el.dataset.path) : lensAt(projected, placeOf(el))?.lens.seen === false,
  );
  return next ? placeOf(next) : null;
}

function placeOf(el: HTMLElement): string | null {
  const { path, lensKey } = el.dataset;
  return path ?? (lensKey ? lensPlace(lensKey) : null);
}

/** How far down the pane a header has to be before the file counts as the one
 * being read. Near the top, because the reader works downwards. */
const READING_LINE = 0.25;

// A pull request or block lens is a place of its own; a file's lens is part of
// its file, and says nothing of where the reader is.
const PLACES = "[data-path], [data-place]";
