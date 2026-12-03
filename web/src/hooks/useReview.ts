import { readingPosition } from "@/lib/readingPosition";
import { queryKeys } from "@/lib/queryKeys";
import { useReadMarks } from "./useReadMarks";
import { useQuery } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "react";
import { api, lensAt, readingOrder } from "@/api";
import { onNudge } from "@/lib/watch";

/** The map, and keeping it current.
 *
 * The repository moving is pushed, not polled: commit in another terminal and
 * the screen catches up on its own. */
export function useReview(onError: (message: string) => void = () => {}) {
  const { data: snapshot, error, refetch } = useQuery({ queryKey: queryKeys.review, queryFn: () => api.review() });
  const [selected, setCurrent] = useState<string | null>(() => readingPosition()?.path ?? null);
  const [stale, setStale] = useState<RefreshReason | null>(null);
  const [generation, setGeneration] = useState(0);
  const { review, toggleViewed, toggleSeen } = useReadMarks(snapshot, generation, onError);
  const current = useMemo(() => {
    if (!review) return null;
    const files = readingOrder(review);
    if (selected && (lensAt(review, selected) || files.some(file => file.path === selected))) return selected;
    return review.firstUnread ?? files[0]?.path ?? null;
  }, [review, selected]);

  useEffect(() => {
    if (review && current !== selected) setCurrent(current);
  }, [review, current, selected]);

  useEffect(() => {
    if (review && error) onError(error.message);
  }, [review, error, onError]);

  async function refresh() {
    if ((await refetch()).isError) return;
    setStale(null);
    setGeneration(previous => previous + 1);
  }

  // A change is announced, not applied. Swapping the map under someone who is
  // halfway through a file would move the blocks and the file they are on; the
  // reader decides when to take it.
  useEffect(() => {
    const off = [
      onNudge("map", () => setStale("map")),
      onNudge("head", () => setStale((previous) => previous ?? "head")),
      // New answers are offered like a new map, for the same reason: they
      // can fold and unfold the files the reader is in the middle of.
      onNudge("lenses", () => setStale((previous) => previous ?? "lenses")),
    ];
    return () => off.forEach((stop) => stop());
  }, []);

  return { review: review ?? null, current, setCurrent, error: review ? null : error?.message, toggleViewed, toggleSeen, stale, generation, refresh };
}

export type RefreshReason = "map" | "head" | "lenses";
