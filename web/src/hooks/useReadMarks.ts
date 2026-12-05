import { useMutation, useMutationState, useQueryClient } from "@tanstack/react-query";
import { useCallback, useMemo } from "react";
import { api, type LensView, type PullRequestView, type ReviewView } from "@/api";
import { withReadMark, type ReadMark } from "@/lib/withReadMark";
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
  const review = useMemo(() => snapshot && pending.reduce(withReadMark, snapshot), [snapshot, pending]);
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

  const submit = useCallback(async (mark: ReadMark, onStart?: (next: ReviewView) => void) => {
    // Consult the mutation cache directly so two gestures in one render see each other.
    const active = client.getMutationCache().findAll({ mutationKey, status: "pending" })
      .map(mutation => mutation.state.variables as ReadMark);
    if (active.some(other => other.kind === mark.kind && other.key === mark.key)) return false;
    if (snapshot && onStart) onStart([...active, mark].reduce(withReadMark, snapshot));
    try {
      await mutateAsync(mark);
      return true;
    } catch (error) {
      onError(said(error));
      return false;
    }
  }, [client, mutateAsync, onError, snapshot]);

  const toggleViewed = useCallback((path: string, viewed: boolean, onStart?: (next: ReviewView) => void) =>
    submit({ kind: "file", key: path, read: viewed }, onStart), [submit]);
  const toggleSeen = useCallback(async (lens: LensView, seen: boolean, onStart?: (next: ReviewView) => void) => {
    const target = lens.target;
    if (!target) return false;
    return submit({ kind: "lens", key: lens.key, read: seen, id: lens.id, target }, onStart);
  }, [submit]);

  return { review, toggleViewed, toggleSeen };
}
