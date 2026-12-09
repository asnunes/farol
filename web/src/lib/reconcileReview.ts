import { replaceEqualDeep } from "@tanstack/react-query";
import type { LensView, ReviewView } from "@/api";

/** Apply confirmed marks in the order the reader is following. A new layout
 * stays behind the refresh button even when an unrelated save refetches it. */
export function reconcileReview(displayed: ReviewView, latest: ReviewView) {
  if (displayed === latest) return { review: latest, updated: false };
  if (
    displayed.headSha !== latest.headSha ||
    displayed.baseSha !== latest.baseSha ||
    displayed.branch !== latest.branch ||
    displayed.base !== latest.base
  ) {
    return { review: displayed, updated: true };
  }

  const latestBlocks = new Map(
    latest.blocks.map((block) => [block.slug, block]),
  );

  const files = new Map(
    latest.blocks.flatMap((block) =>
      block.files.map(
        (file) => [file.path, { file, slug: block.slug }] as const,
      ),
    ),
  );

  const blocks = displayed.blocks.map((block) => {
    const latestBlock = latestBlocks.get(block.slug);

    const sameLenses =
      latestBlock?.lenses.length === block.lenses.length &&
      block.lenses.every((lens, i) => lens.key === latestBlock.lenses[i].key);

    const rows = block.files.map((file) => {
      const entry = files.get(file.path);

      if (!entry) return { ...file, missingBlockLenses: null };
      const saved = entry.file;

      return {
        ...file,
        viewed: saved.viewed,
        covered: saved.covered,
        directlyViewed: saved.directlyViewed,
        seenByLenses: saved.seenByLenses,
        // A map waiting for approval can still show a file under its old block.
        missingBlockLenses:
          entry.slug === block.slug && sameLenses
            ? saved.missingBlockLenses
            : null,
        lenses: reconcileLenses(file.lenses, saved.lenses),
      };
    });

    return {
      ...block,
      files: rows,
      viewedFiles: rows.filter((file) => file.viewed).length,
      lenses: reconcileLenses(block.lenses, latestBlock?.lenses ?? []),
    };
  });

  const rows = blocks.flatMap((block) => block.files);

  const review = {
    ...displayed,
    blocks,
    progressRevision: latest.progressRevision,
    lenses: reconcileLenses(displayed.lenses, latest.lenses),
    viewedFiles: rows.filter((file) => file.viewed).length,
    firstUnread:
      JSON.stringify(displayed.readingOrder) ===
      JSON.stringify(latest.readingOrder)
        ? latest.firstUnread
        : displayed.firstUnread,
  };

  // With only progress fields copied, equality means no new layout needs approval.
  const updated = replaceEqualDeep(review, latest) !== review;

  return {
    review: updated ? replaceEqualDeep(displayed, review) : latest,
    updated,
  };
}

function reconcileLenses(displayed: LensView[], latest: LensView[]) {
  return displayed.map((lens) => {
    const saved = latest.find((candidate) => candidate.key === lens.key);

    if (!saved) return lens;

    const sameContent =
      lens.contentVersion === saved.contentVersion && lens.text === saved.text;

    return {
      ...lens,
      seen: sameContent ? saved.seen : lens.seen,
      canRemoveSeenMark: saved.canRemoveSeenMark,
      canMarkSeen: sameContent && saved.canMarkSeen,
    };
  });
}
