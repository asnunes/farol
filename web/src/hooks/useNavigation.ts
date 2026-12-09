import { useCallback, useRef } from "react";
import {
  lensAt,
  lensKeyOf,
  lensPlace,
  readingOrder,
  type CommentView,
  type LensView,
  type ReviewView,
} from "@/api";
import { unreadAfter } from "@/hooks/useCurrentFile";
import type { CommentActions } from "@/hooks/useComments";
import type { OpenFiles } from "@/hooks/useOpenFiles";
import { scrollToFile, scrollToLens, scrollToThread } from "@/lib/scroll";

/** How the reader moves through the review: where they are in the reading
 * order, going to a file or a lens, the next unread, and what marking
 * something read does to where they stand.
 *
 * Out of `App`, which composes the screen and should not also decide how the
 * reader moves through it; and testable on its own, where it used to be
 * reachable only through the whole page. */
export function useNavigation({
  review,
  current,
  setCurrent,
  toggleViewed,
  toggleSeen,
  files,
  comments,
}: NavigationInputs) {
  const allFiles = review ? readingOrder(review) : [];

  const order = (review?.readingOrder ?? []).map((path) => ({
    path,
    viewed:
      lensAt(review!, path)?.lens.seen ??
      allFiles.find((f) => f.path === path)?.viewed ??
      false,
    covered: allFiles.find((f) => f.path === path)?.covered ?? false,
  }));

  const index = order.findIndex((point) => point.path === current);
  const reading = useRef(allFiles);

  reading.current = allFiles;

  // Moving names the file *and* scrolls to it. Naming it only through the
  // scroll would mean waiting for the observer to answer, and two presses in a
  // row would both count from the file the reader had already left.
  const goTo = useCallback(
    (path: string, asked = false) => {
      setCurrent(path);
      const lensKey = lensKeyOf(path);

      if (lensKey) {
        scrollToLens(lensKey);

        return;
      }
      // Going to a file opens it. Being taken to one that stayed folded away
      // because it had been read would look like arriving nowhere.
      //
      // Through the ref because this function is handed to the keyboard effect
      // and has to keep its identity across renders, while the order it looks
      // the file up in is a new array on every one of them.
      //
      // Not one whose lenses stand in for it: its lenses are on screen, and
      // the code stays behind Show code unless the map puts it in focus.
      // Unless the reader asked for the file by name: then it is the code
      // they want to see.
      const file = reading.current.find((f) => f.path === path);

      if (file) files.set(file, true);
      scrollToFile(path);
    },
    [setCurrent],
  );

  // Where the cursor is, is the browser's to know, so the search from it
  // happens here. Wrapping round is not: the last unread file may be behind
  // you after marking things read, and the one to wrap to is the same
  // first-unread the server hands over for the landing.
  const nextUnread = () => {
    const ahead = order.slice(index + 1).find((f) => !f.viewed)?.path;
    const next = ahead ?? review?.firstUnread;

    if (next) goTo(next);
  };

  // An accepted gesture owns the move. A late save can change the mark, but
  // the reader may already have chosen another place by the time it settles.
  function mark(path: string, viewed: boolean) {
    return toggleViewed(path, viewed, (next) => {
      if (viewed) goToPlace(unreadAfter(path, next));
    });
  }

  function markLens(lens: LensView, seen: boolean) {
    return toggleSeen(lens, seen, (next) => {
      const from =
        lens.target?.kind === "file" ? lens.target.path : lensPlace(lens.key);

      if (seen) goToPlace(unreadAfter(from, next));
    });
  }

  // A place is a file path or `lens:<key>`; going to a lens names it and
  // scrolls, going to a file goes the way the keys do.
  function goToPlace(place: string | null, asked = false) {
    if (!place) return;
    const key = lensKeyOf(place);

    if (key) {
      setCurrent(place);
      scrollToLens(key);
    } else {
      goTo(place, asked);
    }
  }

  // Picked by name from the sidebar: a file the reader wants to see, even one
  // the map left folded behind its lenses.
  const pick = (place: string) => goToPlace(place, true);

  // From the activity box to a thread: its file opened if reading had folded
  // it, the thread opened if the reader had minimised it, and the thread
  // brought to the middle of the pane.
  //
  // A thread off the diff is not in its file but after its block, or at the
  // end of the page, and is always drawn: there is no file to open first.
  // A thread on a lens or a block is drawn where its text is: the lens is
  // reached the way the sidebar reaches it, a file's lens by opening its file.
  const jumpToThread = (thread: CommentView) => {
    comments.expand(thread.id);
    const about = thread.about;

    if (about.kind === "lines") {
      if (!comments.drifted.some((t) => t.id === thread.id)) goTo(about.path);
    } else if (about.kind === "lens" && about.file !== null) {
      goTo(about.file);
    }
    scrollToThread(thread.id);
  };

  return { order, index, goTo, pick, nextUnread, mark, markLens, jumpToThread };
}

export type Navigation = ReturnType<typeof useNavigation>;

type NavigationInputs = {
  review: ReviewView | null;
  /** A file path, or `lens:<key>` for a pull request or block lens. */
  current: string | null;
  setCurrent: (place: string) => void;
  /** True once the server took the mark. */
  toggleViewed: (
    path: string,
    viewed: boolean,
    onStart: (next: ReviewView) => void,
  ) => Promise<boolean>;
  toggleSeen: (
    lens: LensView,
    seen: boolean,
    onStart: (next: ReviewView) => void,
  ) => Promise<boolean>;
  files: OpenFiles;
  comments: Pick<CommentActions, "expand" | "drifted">;
};
