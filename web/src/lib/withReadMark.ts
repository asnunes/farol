import {
  lensAt,
  type FileView,
  type LensTarget,
  type LensView,
  type ReviewView,
} from "@/api";

/** Preview a gesture over the server's current reading contributions. The hook
 * reapplies pending gestures to the confirmed snapshot, so a refused gesture
 * disappears without undoing another pending or confirmed mark. */
export function withReadMark(review: ReviewView, mark: ReadMark): ReviewView {
  const markLens = (lens: LensView) =>
    mark.kind === "lens" && lens.key === mark.key
      ? { ...lens, seen: mark.read, canRemoveSeenMark: mark.read }
      : lens;

  const blocks = review.blocks.map((block) => {
    const files = block.files.map((file) => {
      const marked =
        mark.kind === "file"
          ? file.path === mark.key
            ? {
                ...file,
                directlyViewed: mark.read,
                viewed: mark.read || file.covered,
              }
            : file
          : withLensMark(file, block.slug, mark);

      return { ...marked, lenses: marked.lenses.map(markLens) };
    });

    return {
      ...block,
      lenses: block.lenses.map(markLens),
      files,
      viewedFiles: files.filter((file) => file.viewed).length,
    };
  });

  const projected = {
    ...review,
    blocks,
    lenses: review.lenses.map(markLens),
    viewedFiles: blocks.reduce((count, block) => count + block.viewedFiles, 0),
  };

  const files = new Map(
    blocks.flatMap((block) =>
      block.files.map((file) => [file.path, file] as const),
    ),
  );

  return {
    ...projected,
    firstUnread:
      review.readingOrder.find((place) => {
        const lens = lensAt(projected, place)?.lens;

        return lens ? !lens.seen : files.get(place)?.viewed === false;
      }) ?? null,
  };
}

export type ReadMark =
  | { kind: "file"; key: string; read: boolean }
  | {
      kind: "lens";
      key: string;
      read: boolean;
      id: string;
      target: LensTarget;
      representedPaths: string[];
    };

function withLensMark(file: FileView, block: string, mark: LensMark): FileView {
  const adds = mark.read && mark.representedPaths.includes(file.path);
  const had = file.seenByLenses.includes(mark.key);

  const inBlock =
    mark.target.kind === "block" &&
    mark.target.slug === block &&
    file.missingBlockLenses !== null;

  if (!adds && !had && !inBlock) return file;

  const seenByLenses = membership(file.seenByLenses, mark.key, adds);

  const missingBlockLenses = inBlock
    ? membership(file.missingBlockLenses!, mark.id, !mark.read)
    : file.missingBlockLenses;

  const covered = seenByLenses.length > 0 || missingBlockLenses?.length === 0;

  return {
    ...file,
    seenByLenses,
    missingBlockLenses,
    covered,
    viewed: file.directlyViewed || covered,
  };
}

function membership(values: string[], key: string, present: boolean): string[] {
  if (values.includes(key) === present) return values;

  return present ? [...values, key] : values.filter((value) => value !== key);
}

type LensMark = Extract<ReadMark, { kind: "lens" }>;
