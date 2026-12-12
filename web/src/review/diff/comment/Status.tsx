import { HarnessMark } from "@/components/HarnessMark";
import { WaitingIcon } from "./WaitingIcon";
import { waitingLine } from "./waiting";
import type { WaitingView } from "@/api";

export function Status({ waiting }: StatusProps) {
  return (
    <div className="flex items-center gap-1.5">
      <p
        className="status flex items-center gap-1.5 font-sans text-xs text-comment-ink"
        role="status"
      >
        <WaitingIcon waiting={waiting} />
        {waitingLine(waiting)}
      </p>
      <HarnessMark harness={waiting.on} />
      <span className="text-xs text-ink-muted">
        {waiting.on} ·{" "}
        {waiting.independent ? "Independent" : "Original session"}
        {waiting.stage === "sent" && " · Awaiting confirmation"}
      </span>
    </div>
  );
}

type StatusProps = { waiting: WaitingView };
