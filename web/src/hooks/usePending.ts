import { rememberChoice } from "./useRecipients";
import { useQueryClient } from "@tanstack/react-query";
import { queryKeys } from "@/lib/queryKeys";
import { revalidate } from "@/lib/revalidate";
import { said } from "@/lib/utils";
import { useCommentMutation } from "./useCommentMutation";
import type { Recipient } from "@/wire/Recipient";
import {
  api,
  type CommentView,
  type LoosePendingView,
  type NewAbout,
  type PullRequestView,
  type RemotePendingView,
} from "@/api";
import type { GitHubState } from "@/hooks/useGitHub";
import type { useThreads } from "@/hooks/useComments";

/** The comments for the pull request: whether threads can have one here, each
 * thread's as GitHub holds it, and writing, changing and taking them back.
 *
 * Apart from the threads because it changes with the pull request and the
 * review mode, which the threads know nothing about. */
export function usePending(
  github: GitHubState | null,
  create: ReturnType<typeof useThreads>["create"],
  cache: ReturnType<typeof useThreads>["cache"],
  onError: (message: string) => void,
) {
  const client = useQueryClient();
  const pull = github?.pull ?? null;

  const pending = useCommentMutation(
    "pending",
    (request: PendingRequest) => request.id,
    async (request) => {
      try {
        if (request.kind === "use")
          await cache.save(api.writePending(request.id, request.body));
        else
          await cache.snapshot(
            api.generatePending(request.id, request.instruction, ...request.to),
          );
      } catch (error) {
        void revalidate(client, queryKeys.github.all);
        void revalidate(client, queryKeys.comments.all);
        throw error;
      }

      return true;
    },
    onError,
  );

  // Editing or removing a remote comment can change GitHub without changing a local link.
  async function updateRemote(job: Promise<unknown>) {
    try {
      await job;

      return true;
    } catch (error) {
      void revalidate(client, queryKeys.comments.all);
      void revalidate(client, queryKeys.github.all);
      onError(said(error));

      return false;
    }
  }

  async function writePending(id: string, body: string) {
    return Boolean(await pending.run({ kind: "use", id, body }));
  }

  return {
    /** Whether threads can have comments for the pull request here, as the
     * server decides it. */
    pendingOffered: pull?.pendingOffered ?? false,
    /** The thread's pending comment as GitHub has it, when it has one and
     * GitHub has answered. */
    pendingOf: (id: string): RemotePendingView | undefined => pull?.pending[id],
    /** A file's pending comments that no thread points at. */
    looseOn: (path: string): LoosePendingView[] =>
      pull?.loose.filter((one) => one.path === path) ?? [],
    pendingFor: pending.pendingFor,
    writePending,
    editPending: (id: string, body: string) =>
      updateRemote(
        api.editPending(id, body).then(() => {
          void revalidate(client, queryKeys.github.all);
        }),
      ),
    removePending: (id: string) =>
      updateRemote(
        cache.save(api.removePending(id)).then((thread) => {
          // Removing a linked comment already refreshes GitHub when its link disappears.
          if (!thread) void revalidate(client, queryKeys.github.all);
        }),
      ),
    generate: async (id: string, instruction = "", ...to: [Recipient?]) =>
      Boolean(await pending.run({ kind: "generate", id, instruction, to })),
    /** A thread whose first words go to the pull request as they are. */
    addAsPending: async (
      about: NewAbout,
      body: string,
      onSaved: () => void,
      recipient?: Recipient,
    ) => {
      const saved = await create(about, body, "pending");

      if (!saved) return false;
      if (recipient) rememberChoice(saved.id, recipient);
      onSaved();

      return writePending(saved.id, body);
    },
  };
}

/** What a submit sends: each open thread whose comment is still pending on
 * GitHub, and the pending comments no thread points at. One count for the bar
 * and for the dialog, which used to work it out each on its own. */
export function goingOut(
  pull: PullRequestView,
  threads: CommentView[],
): GoingOut {
  const going = threads.filter(
    (thread) => pull.pending[thread.id]?.state === "pending",
  );

  return { going, count: going.length + pull.loose.length };
}

export type PendingActions = ReturnType<typeof usePending>;

export type GoingOut = { going: CommentView[]; count: number };

export type PendingRequest =
  | { kind: "use"; id: string; body: string }
  | { kind: "generate"; id: string; instruction: string; to: [Recipient?] };
