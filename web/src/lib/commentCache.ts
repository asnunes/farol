import type { QueryClient } from "@tanstack/react-query";
import type { CommentsView, CommentView } from "@/api";
import { queryKeys } from "./queryKeys";
import { revalidate } from "./revalidate";
import { duringWrite } from "./watch";
import { withSavedComment } from "./withSavedComment";

/** Install the confirmation before comparing any filesystem notices received during the write. */
export function commentCache(client: QueryClient, generation: number) {
  const key = queryKeys.comments.at(generation);

  async function patch(update: (view: CommentsView) => CommentsView) {
    const list = client.getQueryCache().find({ queryKey: key });

    const incomplete =
      !list?.isActive() ||
      !list.state.data ||
      list.state.fetchStatus === "fetching";

    await client.cancelQueries({ queryKey: key });
    client.setQueryData<CommentsView>(key, (view) =>
      update(view ?? emptyComments),
    );
    if (incomplete) void revalidate(client, queryKeys.comments.all);
  }

  return {
    save: <T extends CommentView | null>(job: Promise<T>) =>
      duringWrite("comments", async () => {
        const saved = await job;

        if (saved) await patch((view) => withSavedComment(view, saved));

        return saved;
      }),
    snapshot: (job: Promise<CommentsView>) =>
      duringWrite("comments", async () => {
        const view = await job;

        await client.cancelQueries({ queryKey: key });
        client.setQueryData(key, view);
        if (!client.getQueryCache().find({ queryKey: key })?.isActive())
          void revalidate(client, queryKeys.comments.all);
      }),
    remove: (id: string, job: Promise<void>) =>
      duringWrite("comments", async () => {
        await job;
        await patch((view) => withoutComment(view, id));
      }),
  };
}

export const emptyComments: CommentsView = {
  files: {},
  lenses: {},
  blocks: {},
  drifted: [],
  unreadable: [],
  recipients: [],
  actionAgents: {},
  agent: null,
};

export function allComments(view: CommentsView) {
  return [
    ...Object.values(view.files).flat(),
    ...Object.values(view.lenses).flat(),
    ...Object.values(view.blocks).flat(),
    ...view.drifted,
  ];
}

function withoutComment(view: CommentsView, id: string): CommentsView {
  const position = allComments(view).find((thread) => thread.id === id)?.waiting
    ?.position;

  const remove = (threads: CommentView[]) =>
    threads
      .filter((thread) => thread.id !== id)
      .map((thread) => {
        const waiting = thread.waiting;

        if (position && waiting?.position && waiting.position > position) {
          return {
            ...thread,
            waiting: { ...waiting, position: waiting.position - 1 },
          };
        }

        return thread;
      });

  const clean = (groups: Record<string, CommentView[]>) =>
    Object.fromEntries(
      Object.entries(groups).map(([key, threads]) => [key, remove(threads)]),
    );

  return {
    ...view,
    files: clean(view.files),
    blocks: clean(view.blocks),
    lenses: clean(view.lenses),
    drifted: remove(view.drifted),
  };
}
