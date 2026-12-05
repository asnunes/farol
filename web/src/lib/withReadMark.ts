import { blockOf, type BlockView, type FileView, type LensTarget, type LensView, type ReviewView } from "@/api";

export function withReadMark(review: ReviewView, mark: ReadMark): ReviewView {
  if (mark.kind === "file") {
    return updateFile(review, mark.key, file => ({
      ...file, directlyViewed: mark.read, viewed: mark.read || file.covered,
    }));
  }

  const markLens = (lens: LensView) => lens.key === mark.key ? { ...lens, seen: mark.read } : lens;
  const target = mark.target;
  switch (target.kind) {
    case "pr":
      return { ...review, lenses: review.lenses.map(markLens) };
    case "file":
      return updateFile(review, target.path, file => ({ ...file, lenses: file.lenses.map(markLens) }));
    case "block": {
      const block = review.blocks.find(block => block.slug === target.slug);
      if (!block?.lenses.some(lens => lens.key === mark.key && lens.target)) return review;
      return replaceBlock(review, {
        ...block,
        lenses: block.lenses.map(markLens),
        files: block.files.map(file => withBlockLens(file, mark.id, mark.read)),
      });
    }
  }
}

export type ReadMark =
  | { kind: "file"; key: string; read: boolean }
  | { kind: "lens"; key: string; read: boolean; id: string; target: LensTarget };

function updateFile(review: ReviewView, path: string, update: (file: FileView) => FileView): ReviewView {
  const block = blockOf(review, path)?.block;
  if (!block) return review;
  const files = block.files.map(file => file.path === path ? update(file) : file);
  return replaceBlock(review, { ...block, files });
}

function replaceBlock(review: ReviewView, updated: BlockView): ReviewView {
  const viewedFiles = updated.files.filter(file => file.viewed).length;
  const blocks = review.blocks.map(block => block.slug === updated.slug ? { ...updated, viewedFiles } : block);
  return {
    ...review, blocks,
    viewedFiles: blocks.reduce((count, block) => count + block.viewedFiles, 0),
    firstUnread: blocks.flatMap(block => block.files).find(file => !file.viewed)?.path ?? null,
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
