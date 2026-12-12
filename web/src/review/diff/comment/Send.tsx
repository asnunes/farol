import { useDefaultRecipient, useRecipientLabel } from "@/hooks/useRecipients";
import { RecipientMenu } from "@/review/RecipientMenu";
import type { Recipient } from "@/wire/Recipient";
import { useEffect, useRef, useState } from "react";
import { HarnessMark } from "@/components/HarnessMark";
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
export function Send({ comment, agent, actions, pending }: SendProps) {
  const destination = useDefaultRecipient();

  const target =
    destination &&
    (destination.recipient.kind === "origin"
      ? "Original session"
      : "Independent");

  const label = target ? `Send to ${agent} · ${target}` : `Send to ${agent}`;
  const [sent, setSent] = useState<string | null>(null);
  const labelFor = useRecipientLabel();
  const clearing = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearTimeout(clearing.current), []);

  async function press(...to: [Recipient?]) {
    const took = await actions.send(comment.id, ...to);

    if (!took) return;
    setSent(labelFor(to[0], agent));
    window.clearTimeout(clearing.current);
    clearing.current = window.setTimeout(() => setSent(null), CONFIRM_FOR);
  }

  return (
    <span className="agent-split agent-split-primary inline-flex items-center empty:hidden">
      {agent && (
        <LoadingButton
          variant="default"
          size="xs"
          className="sender max-w-full bg-comment-ink text-surface hover:bg-comment-ink/90"
          aria-label={sent ? `Sent to ${sent}` : label}
          title={label}
          loading={pending}
          loadingLabel="Sending…"
          onClick={() => void press()}
        >
          {sent ? (
            <Check className="size-3.5 text-add-ink" aria-hidden="true" />
          ) : (
            <>
              Send to{" "}
              <span aria-hidden="true">
                <HarnessMark harness={agent} className="text-current" />
              </span>{" "}
              {agent}
              {target && ` · ${target}`}
            </>
          )}
        </LoadingButton>
      )}
      {!agent && pending && (
        <span role="status" className="text-xs text-comment-ink">
          Sending…
        </span>
      )}
      <RecipientMenu
        label="Send"
        disabled={pending || !!sent}
        standalone={!agent}
        onChoose={(to) => void press(to)}
      />
    </span>
  );
}

type SendProps = {
  comment: CommentView;
  pending: boolean;
  agent: string | null;
  actions: Pick<CommentActions, "send">;
};
