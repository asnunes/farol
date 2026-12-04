import type { Recipient } from "@/wire/Recipient";
import { queryKeys } from "@/lib/queryKeys";
import { revalidate } from "@/lib/revalidate";
import { withSavedComment } from "@/lib/withSavedComment";
import { useMutation, useMutationState, useQuery, useQueryClient } from "@tanstack/react-query";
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
  const { writePending, save, ...threads } = useThreads(onError, generation);
  return { ...threads, ...useThreadFolds(), ...usePending(github, writePending, save) };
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

  const delivery = useMutation({
    mutationKey: SEND,
    mutationFn: ({ id, to }: Delivery) => api.sendComment(id, ...to),
    onSuccess: () => revalidate(client, queryKeys.comments.all),
    onError: () => { void revalidate(client, queryKeys.comments.all); },
  });
  const sending = useMutationState({
    filters: { mutationKey: SEND, status: "pending" },
    select: mutation => (mutation.state.variables as Delivery).id,
  });
  function send(id: string, ...to: [Recipient?]) {
    const inFlight = client.isMutating({
      mutationKey: SEND,
      predicate: mutation => (mutation.state.variables as Delivery).id === id,
    });
    if (inFlight) return Promise.resolve(false);
    return write(() => delivery.mutateAsync({ id, to }));
  }

  async function writePending(job: () => Promise<unknown>, refreshRemote = false) {
    const ok = await write(job);
    void revalidate(client, queryKeys.comments.all);
    if (refreshRemote || !ok) void revalidate(client, queryKeys.github.all);
    return ok;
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
    add: (about: NewAbout, body: string) => write(() => save(api.addComment(about, body))),
    close: (id: string) => write(async () => {
      await api.closeComment(id);
      await revalidate(client, queryKeys.comments.all);
    }),
    reply: (id: string, body: string, andSend: boolean, ...to: [Recipient?]) =>
      write(async () => {
        await save(api.replyComment(id, body));
        if (andSend) void send(id, ...to);
      }),
    addAndSend: (about: NewAbout, body: string, onSaved: () => void, ...to: [Recipient?]) =>
      write(async () => {
        const { id } = await save(api.addComment(about, body));
        onSaved();
        await delivery.mutateAsync({ id, to });
      }),
    /** Which harness a Send reaches, or null when no session is connected. */
    recipients: found.recipients ?? [],
    agent: found.agent,
    pendingAgent: found.actionAgents?.["thread.pending"] ?? null,
    draftAgent: found.actionAgents?.["pull.draft"] ?? null,
    send,
    isSending: (id: string) => sending.includes(id),
    save,
    writePending,
  };
}

export type ThreadActions = Omit<ReturnType<typeof useThreads>, "save" | "writePending">;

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
export type ProseActions = DrawnThreadActions & Pick<CommentActions, "add" | "addAndSend">;

/** A lens: its threads, found by the lens. */
export type LensActions = ProseActions & Pick<CommentActions, "onLens">;

/** A block's description: its threads, found by the block. */
export type BlockActions = ProseActions & Pick<CommentActions, "onBlock">;

/** A file's diff: threads under their lines, starting one on a span, and the
 * pending comments no thread points at. */
export type DiffActions = DrawnThreadActions &
  Pick<CommentActions, "add" | "addAndSend" | "addAsPending" | "looseOn">;

/** A file's comments, asked for by path.
 *
 * Handed around as this rather than as the whole list plus a filter at each
 * stop: a consumer that cannot narrow cannot narrow differently. */
export type CommentsOn = (path: string) => CommentView[];

/** One array for every file without a comment, so a row that has none is not
 * handed a fresh one on each render. */
const NONE: CommentView[] = [];

const EMPTY: CommentsView = { files: {}, lenses: {}, blocks: {}, drifted: [], unreadable: [], recipients:[], actionAgents: {}, agent: null };

const SEND = ["send-thread"] as const;
type Delivery = { id: string; to: [Recipient?] };
