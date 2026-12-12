import type { ReplyAction } from "@/hooks/useComments";
import { RecipientMark } from "@/review/RecipientMark";
import { RecipientMenu } from "@/review/RecipientMenu";
import type { Recipient } from "@/wire/Recipient";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { LoadingButton } from "@/components/ui/loading-button";
import { Textarea } from "@/components/ui/textarea";

/** Writing back under a comment.
 *
 * With a session connected, "Reply & send" hands the whole conversation to the
 * agent again; plain "Reply" only adds the turn, for a note to self. */
export function ReplyBox({ active, agent, onReply, onCancel }: ReplyBoxProps) {
  const [text, setText] = useState("");
  const saving = active !== null;
  const box = useRef<HTMLTextAreaElement>(null);

  useEffect(() => box.current?.focus(), []);

  async function save(andSend: boolean, ...to: [Recipient?]) {
    if (!text.trim() || saving) return;
    const send = andSend && (agent !== null || to.length > 0);

    await onReply(text, send, ...to);
  }

  return (
    <div className="replybox flex flex-col gap-2">
      <Textarea
        ref={box}
        aria-label="Reply in this conversation"
        className="resize-y border-rule-strong bg-surface font-sans text-sm text-ink"
        rows={2}
        placeholder={
          agent
            ? "⌘↵ to reply and send, ⇧⌘↵ to only reply, esc to close."
            : "⌘↵ to reply, esc to close."
        }
        value={text}
        disabled={saving}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
            e.preventDefault();
            // The plain shortcut does what the highlighted button does.
            void save(!e.shiftKey);
          }
          if (e.key === "Escape") {
            e.preventDefault();
            onCancel();
          }
        }}
      />
      <div className="flex gap-2">
        <LoadingButton
          size="xs"
          variant={agent ? "outline" : "default"}
          loading={active === "reply"}
          loadingLabel="Replying…"
          disabled={!text.trim() || saving}
          onClick={() => void save(false)}
        >
          Reply
        </LoadingButton>
        <Button
          size="xs"
          variant="ghost"
          className="text-ink-muted"
          onClick={onCancel}
        >
          Cancel
        </Button>
        <span className="agent-split agent-split-primary ml-auto inline-flex items-center empty:hidden">
          {agent && (
            <LoadingButton
              size="xs"
              className="bg-comment-ink text-surface hover:bg-comment-ink/90"
              title={`Reply and send the conversation to ${agent}`}
              loading={active === "send"}
              loadingLabel="Sending…"
              disabled={!text.trim() || saving}
              onClick={() => void save(true)}
            >
              Reply &amp; send <RecipientMark agent={agent} />
            </LoadingButton>
          )}
          <RecipientMenu
            label="Reply & send"
            standalone={!agent}
            empty={!text.trim()}
            disabled={saving}
            onChoose={(to) => void save(true, to)}
          />
        </span>
      </div>
    </div>
  );
}

type ReplyBoxProps = {
  active: ReplyAction | null;
  agent: string | null;
  onReply: (
    body: string,
    andSend: boolean,
    recipient?: Recipient,
  ) => Promise<void>;
  onCancel: () => void;
};
