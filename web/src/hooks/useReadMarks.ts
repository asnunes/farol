import { useMutation, useMutationState, useQueryClient } from "@tanstack/react-query";
import { useCallback, useMemo } from "react";
import { api, type LensView, type PullRequestView, type ReviewView, type LensTarget } from "@/api";
import { queryKeys } from "@/lib/queryKeys";
import { revalidate } from "@/lib/revalidate";
import { duringWrite } from "@/lib/watch";
import { said } from "@/lib/utils";

const mutationKey = ["read-mark"] as const;

export function useReadMarks(snapshot: ReviewView | undefined, generation: number, onError: (message: string) => void, beforeSnapshot: (next: ReviewView) => void) {
  const client = useQueryClient();
  const pending = useMutationState({
    filters: { mutationKey, status: "pending" },
    select: mutation => mutation.state.variables as ReadMark,
  });
  const review = useMemo(() => snapshot && pending.reduce(withMark, snapshot), [snapshot, pending]);
  const { mutateAsync } = useMutation({
    mutationKey,
    // File and lens marks can both update the same review's progress on disk.
    scope: { id: "read-marks" },
    mutationFn: (mark: ReadMark) => duringWrite("progress", async () => {
      const confirmed = mark.kind === "file"
        ? await api.setViewed(mark.key, mark.read)
        : await api.seeLens(mark.id, mark.target, mark.read);
      await client.cancelQueries({ queryKey: queryKeys.review });
      beforeSnapshot(confirmed);
      client.setQueryData(queryKeys.review, confirmed);
      const pull = client.getQueryData<PullRequestView>(queryKeys.github.at(generation));
      if (!pull || (pull.connection === "ready" && !pull.drift)) {
        void revalidate(client, queryKeys.github.all);
      }
    }),
  });

  const submit = useCallback(async (mark: ReadMark, onStart?: () => void) => {
    // Consult the mutation cache directly so two gestures in one render see each other.
    const alreadyPending = client.isMutating({
      mutationKey,
      predicate: mutation => {
        const other = mutation.state.variables as ReadMark;
        return other.kind === mark.kind && other.key === mark.key;
      },
    });
    if (alreadyPending) return false;
    onStart?.();
    try {
      await mutateAsync(mark);
      return true;
    } catch (error) {
      onError(said(error));
      return false;
    }
  }, [client, mutateAsync, onError]);

  const toggleViewed = useCallback((path: string, viewed: boolean, onStart?: () => void) =>
    submit({ kind: "file", key: path, read: viewed }, onStart), [submit]);
  const toggleSeen = useCallback(async (lens: LensView, seen: boolean, onStart?: () => void) => {
    const target = lens.target;
    if (!target) return false;
    return submit({ kind: "lens", key: lens.key, read: seen, id: lens.id, target }, onStart);
  }, [submit]);

  return { review, toggleViewed, toggleSeen };
}

// Only project the explicit gesture. The next server snapshot supplies any coverage derived from lenses.
function withMark(review: ReviewView, mark: ReadMark): ReviewView {
  if (mark.kind === "lens") {
    const update = (lens: LensView) => lens.key === mark.key ? { ...lens, seen: mark.read } : lens;
    return {
      ...review,
      lenses: review.lenses.map(update),
      blocks: review.blocks.map(block => ({
        ...block, lenses: block.lenses.map(update),
        files: block.files.map(file => ({ ...file, lenses: file.lenses.map(update) })),
      })),
    };
  }

  let change = 0;
  const blocks = review.blocks.map(block => {
    const file = block.files.find(file => file.path === mark.key);
    if (!file || file.covered || file.viewed === mark.read) return block;
    change = mark.read ? 1 : -1;
    return {
      ...block, viewedFiles: block.viewedFiles + change,
      files: block.files.map(current => current === file ? { ...file, viewed: mark.read } : current),
    };
  });
  if (!change) return review;
  const firstUnread = blocks.flatMap(block => block.files).find(file => !file.viewed)?.path ?? null;
  return { ...review, blocks, viewedFiles: review.viewedFiles + change, firstUnread };
}

type ReadMark =
  | { kind: "file"; key: string; read: boolean }
  | { kind: "lens"; key: string; read: boolean; id: string; target: LensTarget };
