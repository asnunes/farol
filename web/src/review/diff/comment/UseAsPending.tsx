import type { PendingRequest } from "@/hooks/usePending";
import { LoadingButton } from "@/components/ui/loading-button";

/** Take something already said in the thread as its comment for the pull
 * request, when it is already what the author should read. */
export function UseAsPending({ onUse, pending, body }: UseAsPendingProps) {
  return (
    <LoadingButton
      variant="link"
      size="xs"
      className="use-as-pending h-auto p-0 text-xs text-comment-faint hover:text-comment-ink"
      loading={pending?.kind === "use" && pending.body === body}
      disabled={Boolean(pending)}
      loadingLabel="Adding…"
      onClick={() => void onUse()}
    >
      Use as pending comment
    </LoadingButton>
  );
}

type UseAsPendingProps = {
  body: string;
  pending: PendingRequest | undefined;
  onUse: () => Promise<boolean>;
};
