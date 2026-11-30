import { useState } from "react";
import { LoadingButton } from "@/components/ui/loading-button";

/** Take something already said in the thread as its comment for the pull
 * request, when it is already what the author should read. */
export function UseAsPending({ onUse }: UseAsPendingProps) {
  const [busy, setBusy] = useState(false);

  return (
    <LoadingButton
      variant="link"
      size="xs"
      className="use-as-pending h-auto p-0 text-xs text-comment-faint hover:text-comment-ink"
      loading={busy}
      loadingLabel="Adding…"
      onClick={async () => {
        setBusy(true);
        await onUse();
        setBusy(false);
      }}
    >
      Use as pending comment
    </LoadingButton>
  );
}

type UseAsPendingProps = { onUse: () => Promise<boolean> };
