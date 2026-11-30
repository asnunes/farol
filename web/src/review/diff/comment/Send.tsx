import { HarnessMark } from "@/components/HarnessMark";
import { useEffect, useRef, useState } from "react";
import { Check } from "lucide-react";
import { LoadingButton } from "@/components/ui/loading-button";
import type { CommentActions } from "@/hooks/useComments";
import type { CommentView } from "@/api";

/** As long as the copy's tick: the two sit side by side and should answer alike. */
const CONFIRM_FOR = 1500;

/** Hand the comment to the agent session that implemented the branch.
 *
 * The tick means the harness took it, not that the agent read it — neither
 * harness says that much. A failure goes to the page's alert, and Copy stays
 * beside this for whoever would rather paste it. */
export function Send({ comment, agent, actions, held }: SendProps) {
  const [sending, setSending] = useState(false);
  const [sent, setSent] = useState(false);
  const clearing = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearTimeout(clearing.current), []);

  async function press() {
    setSending(true);
    const took = await actions.send(comment.id);
    setSending(false);
    if (!took) return;
    setSent(true);
    window.clearTimeout(clearing.current);
    clearing.current = window.setTimeout(() => setSent(false), CONFIRM_FOR);
  }

  return (
    <LoadingButton
      variant="ghost"
      size="icon-xs"
      className="sender text-comment-faint hover:bg-sunken hover:text-comment-ink"
      aria-label={sent ? `Sent to ${agent}` : `Send to ${agent}`}
      title={held ?? `Send to ${agent}`}
      loading={sending}
      disabled={held !== null}
      onClick={() => void press()}
    >
      {sent ? (
        <Check className="size-3.5 text-add-ink" aria-hidden="true" />
      ) : (
        <HarnessMark harness={agent} className="text-current" />
      )}
    </LoadingButton>
  );
}

type SendProps = {
  comment: CommentView;
  agent: string;
  actions: Pick<CommentActions, "send">;
  /** Why there is nothing to send right now, shown instead of sending. */
  held: string | null;
};
