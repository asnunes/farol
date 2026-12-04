import { RefreshCw } from "lucide-react";
import type { RefreshReason } from "@/hooks/useReview";
import { useState } from "react";
import { LoadingButton } from "@/components/ui/loading-button";

/** Announces a changed branch or map, and takes it when clicked.
 *
 * Announced rather than applied on its own: a map that changes while somebody
 * is halfway through moves the blocks and the file they are reading. */
export function Refresh({ reason, onRefresh }: RefreshProps) {
  const [refreshing, setRefreshing] = useState(false);
  async function refresh() {
    setRefreshing(true);
    try {
      await onRefresh();
    } finally {
      setRefreshing(false);
    }
  }

  return (
    <LoadingButton
      loading={refreshing}
      loadingLabel="Refreshing…"
      variant="ghost"
      size="xs"
      className="refresh rounded-full bg-highlight-dim font-mono text-highlight hover:bg-highlight-dim hover:opacity-80"
      onClick={() => void refresh()}
      title={TITLES[reason]}
    >
      <RefreshCw className="size-3" aria-hidden="true" />
      {LABELS[reason]}
    </LoadingButton>
  );
}

const LABELS: Record<RefreshReason, string> = {
  updated: "review updated",
  map: "new map available",
  head: "branch changed",
  lenses: "new lenses written",
};

const TITLES: Record<RefreshReason, string> = {
  updated: "Review content changed. Click to load the updated review.",
  map: "A newer map was written. Click to read it.",
  head: "The current branch changed. Click to refresh the review.",
  lenses: "The session wrote lenses. Click to read them.",
};

type RefreshProps = { reason: RefreshReason; onRefresh: () => void };
