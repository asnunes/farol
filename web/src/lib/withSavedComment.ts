import type { CommentsView, CommentView } from "@/api";

/** A saved reply stays where the server placed its thread, including off the diff. */
export function withSavedComment(
  view: CommentsView,
  saved: CommentView,
): CommentsView {
  const replace = (thread: CommentView) =>
    thread.id === saved.id ? saved : thread;

  if (view.drifted.some((thread) => thread.id === saved.id)) {
    return { ...view, drifted: view.drifted.map(replace) };
  }

  const about = saved.about;

  const [group, key] =
    about.kind === "lines"
      ? (["files", about.path] as const)
      : about.kind === "lens"
        ? (["lenses", about.key] as const)
        : (["blocks", about.slug] as const);

  const siblings = view[group][key] ?? [];

  const threads = siblings
    .filter((thread) => thread.id !== saved.id)
    .concat(saved);

  threads.sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));

  return { ...view, [group]: { ...view[group], [key]: threads } };
}
