import { useProviderLogins } from "./useProviderLogins";
import { useCommentMutation } from "./useCommentMutation";
import type { Recipient } from "@/wire/Recipient";
import { queryKeys } from "@/lib/queryKeys";
import { revalidate } from "@/lib/revalidate";
import { allComments, commentCache, emptyComments } from "@/lib/commentCache";
import { hashKey, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useRef } from "react";
import { api, type CommentsView, type CommentView, type NewAbout } from "@/api";
import type { GitHubState } from "@/hooks/useGitHub";
import { usePending, type PendingActions } from "@/hooks/usePending";
import { useThreadFolds, type ThreadFolds } from "@/hooks/useThreadFolds";
import { onNudge } from "@/lib/watch";
import { said } from "@/lib/utils";

export function useComments(
  onError: (message: string) => void,
  generation = 0,
  github: GitHubState | null = null,
): CommentActions {
  const { create, cache, ...threads } = useThreads(onError, generation);

  return {
    ...threads,
    ...useThreadFolds(),
    ...usePending(github, create, cache, onError),
  };
}

export function useThreads(
  onError: (message: string) => void,
  generation: number,
) {
  const client = useQueryClient();

  const { data, error } = useQuery({
    queryKey: queryKeys.comments.at(generation),
    queryFn: ({ signal }) => api.comments(signal),
    staleTime: 0,
    refetchOnWindowFocus: true,
  });

  const found = data ?? emptyComments;
  const options = found.recipients ?? [];

  const logins = useProviderLogins(
    options.some((o) => o.recipient.kind === "independent"),
  );

  const recipients = options.map((option) => ({
    ...option,
    checking: option.recipient.kind === "independent" && logins.isPending,
    login:
      option.recipient.kind === "independent"
        ? logins.data?.[option.recipient.provider]
        : undefined,
  }));

  function destination(action: string, name: string | null) {
    const chosen = recipients.find((o) => o.defaultFor.includes(action));

    if (chosen?.checking || chosen?.login === "signed-out") return null;

    return name;
  }

  const cache = commentCache(client, generation);

  useEffect(() => {
    if (error) onError(said(error));
  }, [error, onError]);
  useEffect(() => {
    const reload = () => void revalidate(client, queryKeys.comments.all);

    const changed = onNudge("comments", (changes) => {
      const view = client.getQueryData<CommentsView>(
        queryKeys.comments.at(generation),
      );

      if (!view || !changes.length || view.unreadable.length) return reload();

      const versions = new Map(
        allComments(view).map((thread) => [thread.id, thread.revision]),
      );

      if (
        changes.some(
          (change) => (versions.get(change.key) ?? null) !== change.value,
        )
      )
        reload();
    });

    const off = [changed, onNudge("reconnected", reload)];

    return () => off.forEach((stop) => stop());
  }, [client, generation]);

  const all = useMemo(() => allComments(found), [found]);

  // A CLI or agent can attach a GitHub comment while this tab is open.
  // Ordinary conversation turns never change that association.
  const pendingLinks = useMemo(
    () =>
      JSON.stringify(
        all
          .flatMap((thread) =>
            thread.pending ? [[thread.id, thread.pending.id]] : [],
          )
          .sort(),
      ),
    [all],
  );

  const previousLinks = useRef("[]");

  useEffect(() => {
    if (!data) return;
    if (previousLinks.current !== pendingLinks) {
      void revalidate(client, queryKeys.github.all);
    }
    previousLinks.current = pendingLinks;
  }, [client, data, pendingLinks]);

  async function write(job: () => Promise<unknown>) {
    try {
      await job();

      return true;
    } catch (e) {
      onError(said(e));

      return false;
    }
  }

  const creation = useCommentMutation(
    "create",
    (draft: Draft) => hashKey([draft.about]),
    (draft) => cache.save(api.addComment(draft.about, draft.body)),
    onError,
  );

  const replies = useCommentMutation(
    "reply",
    (reply: Reply) => reply.id,
    (reply) => cache.save(api.replyComment(reply.id, reply.body)),
    onError,
  );

  const delivery = useCommentMutation(
    "send",
    (request: Delivery) => request.id,
    async ({ id, to }) => {
      try {
        await cache.snapshot(api.sendComment(id, ...to));
      } catch (error) {
        void revalidate(client, queryKeys.comments.all);
        throw error;
      }

      return true;
    },
    onError,
  );

  function create(about: NewAbout, body: string, action: CommentAction) {
    return creation.run({ about, body, action });
  }

  async function send(id: string, ...to: [Recipient?]) {
    return Boolean(await delivery.run({ id, to }));
  }

  return {
    /** This file's comments: what is counted beside it and what is drawn under
     * its lines, which are the same array because the server sent them as one.
     * A lookup and not a filter — the cut was decided before it got here. */
    on: useCallback((path: string) => found.files[path] ?? NONE, [found.files]),
    /** A lens's threads, by the key its section carries. */
    onLens: useCallback(
      (key: string) => found.lenses[key] ?? NONE,
      [found.lenses],
    ),
    /** The threads on a block's description. */
    onBlock: useCallback(
      (slug: string) => found.blocks[slug] ?? NONE,
      [found.blocks],
    ),
    unreadable: found.unreadable,
    /** Whether the threads have come back at least once. */
    loaded: data !== undefined,
    /** Every thread, on the diff or off it, for what counts them across files. */
    all,
    /** Threads whose lines the diff no longer shows. */
    drifted: found.drifted,
    composing: (about: NewAbout) =>
      creation.pendingFor(hashKey([about]))?.action ?? null,
    replying: (id: string) => replies.pendingFor(id)?.action ?? null,
    add: async (about: NewAbout, body: string) =>
      Boolean(await create(about, body, "comment")),
    close: (id: string) => write(() => cache.remove(id, api.closeComment(id))),
    reply: async (
      id: string,
      body: string,
      andSend: boolean,
      ...to: [Recipient?]
    ) => {
      const saved = await replies.run({
        id,
        body,
        action: andSend ? "send" : "reply",
      });

      if (!saved) return false;
      if (andSend) void send(id, ...to);

      return true;
    },
    addAndSend: async (
      about: NewAbout,
      body: string,
      onSaved: () => void,
      ...to: [Recipient?]
    ) => {
      const saved = await create(about, body, "send");

      if (!saved) return false;
      onSaved();

      return send(saved.id, ...to);
    },
    recipients,
    agent: destination("thread.answer", found.agent),
    pendingAgent: destination(
      "thread.pending",
      found.actionAgents?.["thread.pending"] ?? null,
    ),
    draftAgent: destination(
      "pull.draft",
      found.actionAgents?.["pull.draft"] ?? null,
    ),
    send,
    isSending: (id: string) => Boolean(delivery.pendingFor(id)),
    create,
    cache,
  };
}

export type ThreadActions = Omit<
  ReturnType<typeof useThreads>,
  "create" | "cache"
>;

/** Everything the screen can do to a comment, handed down to the diff: the
 * threads, which of them are folded, and their comments for the pull request.
 * A component that needs only part of it takes a `Pick` of it. */
export type CommentActions = ThreadActions & ThreadFolds & PendingActions;

/** What one drawn thread can do: its question, its conversation, its comment
 * for the pull request. Every place a thread is drawn hands down this much
 * and no more. */
export type DrawnThreadActions = Pick<
  CommentActions,
  | "agent"
  | "pendingAgent"
  | "pendingOffered"
  | "pendingOf"
  | "replying"
  | "pendingFor"
  | "isSending"
  | "isMinimized"
  | "toggleMinimized"
  | "writePending"
  | "editPending"
  | "removePending"
  | "generate"
  | "send"
  | "reply"
  | "close"
>;

/** Threads on prose, a lens or a block's description, and starting one. */
export type ProseActions = DrawnThreadActions &
  Pick<CommentActions, "composing" | "add" | "addAndSend">;

/** A lens: its threads, found by the lens. */
export type LensActions = ProseActions & Pick<CommentActions, "onLens">;

/** A block's description: its threads, found by the block. */
export type BlockActions = ProseActions & Pick<CommentActions, "onBlock">;

/** A file's diff: threads under their lines, starting one on a span, and the
 * pending comments no thread points at. */
export type DiffActions = DrawnThreadActions &
  Pick<
    CommentActions,
    "composing" | "add" | "addAndSend" | "addAsPending" | "looseOn"
  >;

/** A file's comments, asked for by path.
 *
 * Handed around as this rather than as the whole list plus a filter at each
 * stop: a consumer that cannot narrow cannot narrow differently. */
export type CommentsOn = (path: string) => CommentView[];

export type CommentAction = "comment" | "send" | "pending";
export type ReplyAction = "reply" | "send";

/** One array for every file without a comment, so a row that has none is not
 * handed a fresh one on each render. */
const NONE: CommentView[] = [];

type Draft = { about: NewAbout; body: string; action: CommentAction };
type Reply = { id: string; body: string; action: ReplyAction };
type Delivery = { id: string; to: [Recipient?] };
