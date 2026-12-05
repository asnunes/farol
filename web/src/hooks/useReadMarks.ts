import { useMutation, useMutationState, useQueryClient } from "@tanstack/react-query";
import { useCallback, useMemo } from "react";
import { api, type FileView, type LensView, type PullRequestView, type ReviewView, type LensTarget } from "@/api";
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

  const submit = useCallback(async (mark: ReadMark, onStart?: (next: ReviewView) => void) => {
    // Consult the mutation cache directly so two gestures in one render see each other.
    const active = client.getMutationCache().findAll({ mutationKey, status: "pending" })
      .map(mutation => mutation.state.variables as ReadMark);
    if (active.some(other => other.kind === mark.kind && other.key === mark.key)) return false;
    if (snapshot && onStart) onStart(withMark(active.reduce(withMark, snapshot), mark));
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

function withMark(review: ReviewView, mark: ReadMark): ReviewView {
  const updateLens = (lens: LensView) =>
    mark.kind === "lens" && lens.key === mark.key ? { ...lens, seen: mark.read } : lens;
  const blocks = review.blocks.map(block => {
    const markingBlock = mark.kind === "lens" && mark.target.kind === "block" && mark.target.slug === block.slug;
    if (markingBlock && !block.lenses.some(lens => lens.key === mark.key && lens.target)) return block;
    const files = block.files.map(file => {
      if (mark.kind === "file") {
        return mark.key === file.path
          ? { ...file, directlyViewed: mark.read, viewed: mark.read || file.covered }
          : file;
      }
      if (markingBlock) {
        return withBlockLens(file, mark.id, mark.read);
      }
      if (mark.target.kind === "file" && mark.target.path === file.path) {
        return { ...file, lenses: file.lenses.map(updateLens) };
      }
      return file;
    });
    return { ...block, lenses: block.lenses.map(updateLens), files, viewedFiles: files.filter(file => file.viewed).length };
  });
  const files = blocks.flatMap(block => block.files);
  return {
    ...review, blocks, lenses: review.lenses.map(updateLens),
    viewedFiles: blocks.reduce((count, block) => count + block.viewedFiles, 0),
    firstUnread: files.find(file => !file.viewed)?.path ?? null,
  };
}

function withBlockLens(file: FileView, id: string, seen: boolean): FileView {
  const missing = file.missingBlockLenses;
  if (missing === null) return file;
  const alreadySeen = !missing.includes(id);
  if (seen === alreadySeen) return file;
  const missingBlockLenses = seen ? missing.filter(other => other !== id) : [...missing, id];
  const covered = missingBlockLenses.length === 0;
  return { ...file, missingBlockLenses, covered, viewed: file.directlyViewed || covered };
}

type ReadMark =
  | { kind: "file"; key: string; read: boolean }
  | { kind: "lens"; key: string; read: boolean; id: string; target: LensTarget };
