import { RecipientMenu } from "@/review/RecipientMenu";
import type { Recipient } from "@/wire/Recipient";
import { useState } from "react";
import { CircleAlert } from "lucide-react";
import { LoadingButton } from "@/components/ui/loading-button";

/** What the reviewer wrote and did not send, and the way to send it. */
export function Unsent({ agent, reply, onSend }: UnsentProps) {
  const [sending, setSending] = useState(false);

  async function press(...to: [Recipient?]) {
    setSending(true);
    try {
      await onSend(...to);
    } finally {
      setSending(false);
    }
  }
  return (
    <p className="unsent flex items-center gap-1.5 font-sans text-xs text-comment-ink" role="status">
      <CircleAlert className="size-3.5" aria-hidden="true" />
      {reply ? `Your reply was not sent to ${agent}.` : `Not sent to ${agent}.`}
      <span className="inline-flex items-center">
        <LoadingButton
          variant="link"
          size="xs"
          className="h-auto p-0 text-xs text-comment-ink underline"
          loading={sending}
          loadingLabel="Sending…"
          onClick={() => void press()}
        >
          Send it now
        </LoadingButton>
        <RecipientMenu label="Send" disabled={sending} onChoose={(to) => void press(to)} />
      </span>
    </p>
  );
}

type UnsentProps = {
  agent: string;
  /** Whether what is unsent is a reply, rather than the comment itself. */
  reply: boolean;
  onSend: (recipient?: Recipient) => Promise<boolean>;
};
