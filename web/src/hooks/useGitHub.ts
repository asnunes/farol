import type { Recipient } from "@/wire/Recipient";
import { queryKeys } from "@/lib/queryKeys";
import { revalidate } from "@/lib/revalidate";
import { useCallback, useEffect } from "react";
import {
  api,
  type ReviewMode,
  type PullRequestView,
  type Verdict,
} from "@/api";
import { duringWrite, onNudge } from "@/lib/watch";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { said } from "@/lib/utils";

/** How long to wait before each look at the pull request after a push. */
const AFTER_PUSH = [0, 1500, 3000, 5000];

/** The pull request, the review mode, and each thread's pending comment as
 * GitHub holds it.
 *
 * Asked apart from the threads, because this one goes to the network and the
 * threads should be on screen before it answers. */
export function useGitHub(onError: (message: string) => void, generation = 0) {
  const client = useQueryClient();

  const {
    data: pull,
    error,
    refetch,
  } = useQuery({
    queryKey: queryKeys.github.at(generation),
    queryFn: ({ signal }) => api.github(signal),
    refetchOnWindowFocus: ({ state: { data } }) =>
      data &&
      ((data.connection !== "ready" && data.connection !== "no-remote") ||
        data.drift !== null)
        ? "always"
        : false,
  });

  const invalidate = useCallback(
    () => revalidate(client, queryKeys.github.all),
    [client],
  );

  useEffect(() => {
    if (error) onError(said(error));
  }, [error, onError]);
  useEffect(() => {
    const off = (["head", "pull-request", "reconnected"] as const).map((kind) =>
      onNudge(kind, () => void invalidate()),
    );

    off.push(
      onNudge("mode", (changes) => {
        const pull = client.getQueryData<PullRequestView>(
          queryKeys.github.at(generation),
        );

        if (
          !pull ||
          !changes.length ||
          changes.some((change) => change.value !== pull.mode.revision)
        )
          void invalidate();
      }),
    );

    return () => off.forEach((stop) => stop());
  }, [client, generation, invalidate]);

  const sync = useMutation({
    mutationFn: api.syncRead,
    onSuccess: async (synced) => {
      const queryKey = queryKeys.github.at(generation);

      // A lookup started before the POST can still return the old read marks.
      await client.cancelQueries({ queryKey, exact: true });
      client.setQueryData<PullRequestView>(queryKey, (pull) =>
        pull?.number === synced.number ? { ...pull, readsSynced: true } : pull,
      );
    },
    onError: () => {
      void invalidate();
    },
  });

  const submit = useMutation({
    mutationFn: ({ verdict, summary }: Submission) =>
      api.submitReview(verdict, summary),
    onSuccess: invalidate,
  });

  const mode = useMutation({
    mutationFn: (value: ReviewMode) =>
      duringWrite("mode", async () => {
        const choice = await api.chooseMode(value);
        const queryKey = queryKeys.github.at(generation);
        const wasFetching = client.isFetching({ queryKey }) > 0;

        await client.cancelQueries({ queryKey });
        client.setQueryData<PullRequestView>(
          queryKey,
          (current) =>
            current && {
              ...current,
              mode: choice,
              pendingOffered:
                choice.allowsPending && current.connection === "ready",
            },
        );
        if (wasFetching || !client.getQueryData(queryKey)) void invalidate();
      }),
    onError: () => {
      void invalidate();
    },
  });

  // Closing the confirmation triggers the reload, so it can still show the PR URL.
  const open = useMutation({
    mutationFn: ({ title, body }: PullDraft) => api.openPull(title, body),
  });

  const draft = useMutation({ mutationFn: api.generatePullDraft });

  const push = useMutation({
    mutationFn: api.pushBranch,
    onSuccess: async () => {
      // The push can finish before GitHub advances the PR head.
      for (const wait of AFTER_PUSH) {
        await new Promise((done) => setTimeout(done, wait));
        const next = await refetch();

        if (next.isError || !next.data?.drift) break;
      }
    },
  });

  async function report<T>(job: Promise<T>) {
    try {
      return await job;
    } catch (e) {
      onError(said(e));

      return null;
    }
  }

  return {
    pull: pull ?? null,
    reload: invalidate,
    syncing: sync.isPending,
    submittingVerdict: submit.isPending ? submit.variables.verdict : null,
    requestingDraft: draft.isPending,
    pushing: push.isPending,
    creating: open.isPending,
    switchingMode: mode.isPending,
    chooseMode: async (value: ReviewMode) => {
      await report(mode.mutateAsync(value));
    },
    openPull: (title: string, body: string) =>
      report(open.mutateAsync({ title, body })),
    generatePullDraft: async (recipient?: Recipient) =>
      (await report(draft.mutateAsync(recipient))) !== null,
    push: async () => (await report(push.mutateAsync())) !== null,
    syncRead: () => report(sync.mutateAsync()),
    submit: (verdict: Verdict, summary: string) =>
      report(submit.mutateAsync({ verdict, summary })),
  };
}

export type GitHubState = ReturnType<typeof useGitHub>;

type Submission = { verdict: Verdict; summary: string };
type PullDraft = { title: string; body: string };
