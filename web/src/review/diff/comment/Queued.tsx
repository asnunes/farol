import { Clock } from "lucide-react";
import { HarnessMark } from "@/components/HarnessMark";
import { ordinal } from "./waiting";
import type { WaitingView } from "@/api";

export function Queued({ waiting }: QueuedProps) {
  return (
    <span className="queued flex items-center gap-2">
      <span
        className="flex items-center gap-1 font-sans text-xs text-comment-ink"
        role="status"
      >
        <Clock className="size-3.5" aria-hidden="true" />
        Queued{waiting.position ? `, ${ordinal(waiting.position)}` : ""}
      </span>
      <HarnessMark harness={waiting.on} />
      <span className="text-xs text-ink-muted">{waiting.on}</span>
    </span>
  );
}

type QueuedProps = {
  waiting: WaitingView;
};
