import { reconcileReview } from "@/lib/reconcileReview";
import { revalidate } from "@/lib/revalidate";
import { readingPosition } from "@/lib/readingPosition";
import { queryKeys } from "@/lib/queryKeys";
import { useReadMarks } from "./useReadMarks";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  api,
  lensAt,
  readingOrder,
  type FileView,
  type LensView,
  type ReviewView,
} from "@/api";
import { onNudge } from "@/lib/watch";

/** The map, and keeping it current.
 *
 * The repository moving is pushed, not polled: commit in another terminal and
 * the screen catches up on its own. */
export function useReview(
  onError: (message: string) => void = () => {},
  keepOpen?: KeepOpen,
) {
  const client = useQueryClient();
  const beforeSnapshot = useRef<(next: ReviewView) => void>(() => {});

  const {
    data: snapshot,
    error,
    refetch,
  } = useQuery({
    queryKey: queryKeys.review,
    queryFn: async ({ signal }) => {
      const next = await api.review(signal);

      if (!signal.aborted) beforeSnapshot.current(next);

      return next;
    },
  });

  const [selected, setCurrent] = useState<string | null>(
    () => readingPosition()?.path ?? null,
  );

  const [stale, setStale] = useState<RefreshReason | null>(null);
  const [generation, setGeneration] = useState(0);
  const [displayed, setDisplayed] = useState<ReviewView>();

  const reconciled = useMemo(
    () =>
      displayed && snapshot
        ? reconcileReview(displayed, snapshot)
        : { review: snapshot, updated: false },
    [displayed, snapshot],
  );

  useEffect(() => {
    if (!reconciled.updated && snapshot) setDisplayed(snapshot);
  }, [snapshot, reconciled.updated]);

  const { review, toggleViewed, toggleSeen } = useReadMarks(
    reconciled.review,
    generation,
    onError,
    (next) => beforeSnapshot.current(next),
    () => setStale("updated"),
  );

  const current = useMemo(() => {
    if (!review) return null;
    const files = readingOrder(review);

    if (
      selected &&
      (lensAt(review, selected) || files.some((file) => file.path === selected))
    )
      return selected;

    return review.firstUnread ?? files[0]?.path ?? null;
  }, [review, selected]);

  // Remote marks can fold the very passage the reader has open. Use the
  // current place when the response arrives, even if they moved during the GET.
  beforeSnapshot.current = (next) => {
    if (
      !keepOpen ||
      !review ||
      !current ||
      review.headSha !== next.headSha ||
      review.baseSha !== next.baseSha
    )
      return;
    const file = readingOrder(review).find((row) => row.path === current);

    if (file) {
      const saved = readingOrder(next).find((row) => row.path === current);

      if (saved && saved.directlyViewed !== file.directlyViewed)
        keepOpen.file(file);

      return;
    }
    const lens = lensAt(review, current)?.lens;
    const saved = lensAt(next, current)?.lens;

    if (lens && saved && lens.seen !== saved.seen && lens.text === saved.text)
      keepOpen.lens(lens);
  };

  useEffect(() => {
    if (review && current !== selected) setCurrent(current);
  }, [review, current, selected]);

  useEffect(() => {
    if (review && error) onError(error.message);
  }, [review, error, onError]);

  async function refresh() {
    if (client.isFetching({ queryKey: queryKeys.review, exact: true })) return;
    const result = await refetch();

    if (result.isError) return;
    setDisplayed(result.data);
    setStale(null);
    setGeneration((previous) => previous + 1);
  }

  // A change is announced, not applied. Swapping the map under someone who is
  // halfway through a file would move the blocks and the file they are on; the
  // reader decides when to take it.
  useEffect(() => {
    const reload = () => {
      void revalidate(client, queryKeys.review);
    };

    const off = [
      onNudge("reconnected", reload),
      onNudge("progress", (changes) => {
        const current = client.getQueryData<ReviewView>(queryKeys.review);

        if (
          !current ||
          !changes.length ||
          changes.some((change) => change.value !== current.progressRevision)
        )
          reload();
      }),
      onNudge("map", () => setStale("map")),
      onNudge("head", () => setStale((previous) => previous ?? "head")),
      // New answers are offered like a new map, for the same reason: they
      // can fold and unfold the files the reader is in the middle of.
      onNudge("lenses", () => setStale((previous) => previous ?? "lenses")),
    ];

    return () => off.forEach((stop) => stop());
  }, [client]);

  const reason: RefreshReason | null =
    stale ?? (reconciled.updated ? "updated" : null);

  return {
    review: review ?? null,
    current,
    setCurrent,
    error: review ? null : error?.message,
    toggleViewed,
    toggleSeen,
    stale: reason,
    generation,
    refresh,
  };
}

export type RefreshReason = "updated" | "map" | "head" | "lenses";

type KeepOpen = {
  file: (file: FileView) => void;
  lens: (lens: LensView) => void;
};
