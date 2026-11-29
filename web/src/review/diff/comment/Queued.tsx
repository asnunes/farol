import { Clock, Send } from "lucide-react";
import { Button } from "@/components/ui/button";
import { HarnessMark } from "@/components/HarnessMark";
import { ordinal } from "./waiting";
import type { WaitingView } from "@/api";

/** A thread held back while the agent is on another, said on the question's
 * own line: its place in line, and the way past the one ahead.
 *
 * The way past stays for as long as it waits, because whether the thread
 * ahead is stuck is only known later, never when this one was sent. */
export function Queued({ waiting, onSendAnyway }: QueuedProps) {
  return (
    <span className="queued flex items-center gap-2">
      <span className="flex items-center gap-1 font-sans text-xs text-comment-ink" role="status">
        <Clock className="size-3.5" aria-hidden="true" />
        Queued{waiting.position ? `, ${ordinal(waiting.position)}` : ""}
      </span>
      <HarnessMark harness={waiting.on} />
      <Button
        variant="outline"
        size="xs"
        className="gap-1 border-comment-rule font-sans text-xs text-comment-ink hover:bg-comment-dim hover:text-comment-ink"
        title={`Sends it to ${waiting.on} now, while it is still on another thread`}
        onClick={onSendAnyway}
      >
        <Send className="size-3" aria-hidden="true" />
        Send anyway
      </Button>
    </span>
  );
}

type QueuedProps = {
  waiting: WaitingView;
  /** Send it now, ahead of the thread the agent is on. */
  onSendAnyway: () => void;
};
