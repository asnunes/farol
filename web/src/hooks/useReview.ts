import { readingPosition } from "@/lib/readingPosition";
import { queryKeys } from "@/lib/queryKeys";
import { revalidate } from "@/lib/revalidate";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useState } from "react";
import { api, lensAt, readingOrder, type LensView, type PullRequestView } from "@/api";
import { onNudge } from "@/lib/watch";
import { said } from "@/lib/utils";

/** The map, and keeping it current.
 *
 * The repository moving is pushed, not polled: commit in another terminal and
 * the screen catches up on its own. */
export function useReview(onError: (message: string) => void = () => {}) {
  const client = useQueryClient();
  const { data: review, error, refetch } = useQuery({ queryKey: queryKeys.review, queryFn: () => api.review() });
  const [selected, setCurrent] = useState<string | null>(() => readingPosition()?.path ?? null);
  const [stale, setStale] = useState<RefreshReason | null>(null);
  const [generation, setGeneration] = useState(0);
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

  // A mark that did not take is said where every other failed write is, and
  // answered with false. Thrown, it went nowhere: the callers only `void` it.
  const { mutateAsync } = useMutation({
    mutationFn: (job: () => Promise<unknown>) => job(),
    onSuccess: async () => {
      const pull = client.getQueryData<PullRequestView>(queryKeys.github.at(generation));
      if (!pull || (pull.connection === "ready" && !pull.drift)) {
        void revalidate(client, queryKeys.github.all);
      }
      await revalidate(client, queryKeys.review);
    },
  });
  const mark = useCallback(
    async (job: () => Promise<unknown>) => {
      try {
        await mutateAsync(job);
      } catch (e) {
        onError(said(e));
        return false;
      }
      return true;
    },
    [mutateAsync, onError],
  );

  const toggleViewed = useCallback(
    (path: string, viewed: boolean) => mark(() => api.setViewed(path, viewed)),
    [mark],
  );

  const toggleSeen = useCallback(
    async (lens: LensView, seen: boolean) => {
      const target = lens.target;
      if (!target) return false;
      return mark(() => api.seeLens(lens.id, target, seen));
    },
    [mark],
  );

  return { review: review ?? null, current, setCurrent, error: review ? null : error?.message, toggleViewed, toggleSeen, stale, generation, refresh };
}

export type RefreshReason = "map" | "head" | "lenses";
