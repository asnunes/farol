import { useCommentMutation } from "./useCommentMutation";
import type { Recipient } from "@/wire/Recipient";
import { queryKeys } from "@/lib/queryKeys";
import { revalidate } from "@/lib/revalidate";
import { withSavedComment } from "@/lib/withSavedComment";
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
  const { create, ...threads } = useThreads(onError, generation);
  return { ...threads, ...useThreadFolds(), ...usePending(github, create, onError) };
}

export function useThreads(onError: (message: string) => void, generation: number) {
  const client = useQueryClient();
  const { data, error } = useQuery({ queryKey: queryKeys.comments.at(generation), queryFn: ({ signal }) => api.comments(signal) });
  const found = data ?? EMPTY;
  useEffect(() => {
    if (error) onError(said(error));
  }, [error, onError]);
  useEffect(() => {
    const reload = () => void revalidate(client, queryKeys.comments.all);
    const off = [onNudge("comments", reload), onNudge("reconnected", reload)];
    return () => off.forEach(stop => stop());
  }, [client]);

  const all = useMemo(() => [
    ...Object.values(found.files).flat(),
    ...Object.values(found.lenses).flat(),
    ...Object.values(found.blocks).flat(),
    ...found.drifted,
  ], [found]);

  // A CLI or agent can attach a GitHub comment while this tab is open.
  // Ordinary conversation turns never change that association.
  const pendingLinks = useMemo(() => JSON.stringify(all.flatMap(thread =>
    thread.pending ? [[thread.id, thread.pending.id]] : []).sort()), [all]);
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

  async function save(job: Promise<CommentView>) {
    const comment = await job;
    const queryKey = queryKeys.comments.at(generation);
    const list = client.getQueryCache().find({ queryKey });
    const needsList = !list?.isActive() || !list.state.data || list.state.fetchStatus === "fetching";
    // An older list response must not erase a POST that just succeeded.
    await client.cancelQueries({ queryKey });
    client.setQueryData<CommentsView>(queryKey, view => withSavedComment(view ?? EMPTY, comment));
    if (needsList) void revalidate(client, queryKeys.comments.all);
    return comment;
  }

  const creation = useCommentMutation("create", (draft: Draft) => hashKey([draft.about]),
    draft => save(api.addComment(draft.about, draft.body)), onError);
  const replies = useCommentMutation("reply", (reply: Reply) => reply.id,
    reply => save(api.replyComment(reply.id, reply.body)), onError);
  const delivery = useCommentMutation("send", (request: Delivery) => request.id, async ({ id, to }) => {
    try {
      await api.sendComment(id, ...to);
    } catch (error) {
      void revalidate(client, queryKeys.comments.all);
      throw error;
    }
    await revalidate(client, queryKeys.comments.all);
    return true;
  }, onError);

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
    onLens: useCallback((key: string) => found.lenses[key] ?? NONE, [found.lenses]),
    /** The threads on a block's description. */
    onBlock: useCallback((slug: string) => found.blocks[slug] ?? NONE, [found.blocks]),
    unreadable: found.unreadable,
    /** Whether the threads have come back at least once. */
    loaded: data !== undefined,
    /** Every thread, on the diff or off it, for what counts them across files. */
    all,
    /** Threads whose lines the diff no longer shows. */
    drifted: found.drifted,
    composing: (about: NewAbout) => creation.pendingFor(hashKey([about]))?.action ?? null,
    replying: (id: string) => replies.pendingFor(id)?.action ?? null,
    add: async (about: NewAbout, body: string) => Boolean(await create(about, body, "comment")),
    close: (id: string) => write(async () => {
      await api.closeComment(id);
      await revalidate(client, queryKeys.comments.all);
    }),
    reply: async (id: string, body: string, andSend: boolean, ...to: [Recipient?]) => {
      const saved = await replies.run({ id, body, action: andSend ? "send" : "reply" });
      if (!saved) return false;
      if (andSend) void send(id, ...to);
      return true;
    },
    addAndSend: async (about: NewAbout, body: string, onSaved: () => void, ...to: [Recipient?]) => {
      const saved = await create(about, body, "send");
      if (!saved) return false;
      onSaved();
      return send(saved.id, ...to);
    },
    /** Which harness a Send reaches, or null when no session is connected. */
    recipients: found.recipients ?? [],
    agent: found.agent,
    pendingAgent: found.actionAgents?.["thread.pending"] ?? null,
    draftAgent: found.actionAgents?.["pull.draft"] ?? null,
    send,
    isSending: (id: string) => Boolean(delivery.pendingFor(id)),
    create,
  };
}

export type ThreadActions = Omit<ReturnType<typeof useThreads>, "create">;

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
export type ProseActions = DrawnThreadActions & Pick<CommentActions, "composing" | "add" | "addAndSend">;

/** A lens: its threads, found by the lens. */
export type LensActions = ProseActions & Pick<CommentActions, "onLens">;

/** A block's description: its threads, found by the block. */
export type BlockActions = ProseActions & Pick<CommentActions, "onBlock">;

/** A file's diff: threads under their lines, starting one on a span, and the
 * pending comments no thread points at. */
export type DiffActions = DrawnThreadActions &
  Pick<CommentActions, "composing" | "add" | "addAndSend" | "addAsPending" | "looseOn">;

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

const EMPTY: CommentsView = { files: {}, lenses: {}, blocks: {}, drifted: [], unreadable: [], recipients:[], actionAgents: {}, agent: null };

type Draft = { about: NewAbout; body: string; action: CommentAction };
type Reply = { id: string; body: string; action: ReplyAction };
type Delivery = { id: string; to: [Recipient?] };
