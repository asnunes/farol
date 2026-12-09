import type { PendingRequest } from "@/hooks/usePending";
import { HarnessMark } from "@/components/HarnessMark";
import { Prose } from "@/review/Prose";
import { UseAsPending } from "./UseAsPending";
import type { ReplyView } from "@/api";

/** The turns after the question, each signed by who wrote it. */
export function Replies({ replies, onUse, pending }: RepliesProps) {
  return (
    <ol className="replies flex flex-col gap-2">
      {replies.map((reply, i) => (
        <li
          key={i}
          className={
            reply.from === "agent"
              ? "reply agent grid grid-cols-[auto_minmax(0,1fr)] items-start gap-x-2 border-l-2 border-comment-ink pl-3"
              : "reply reviewer border-l-2 border-rule-strong pl-3"
          }
        >
          {reply.from === "agent" ? (
            <span className="who mt-1">
              <HarnessMark harness={reply.name} />
            </span>
          ) : (
            <span className="who block font-mono text-xs text-comment-ink">
              {reply.name}
            </span>
          )}
          <Prose className="body font-sans text-sm leading-relaxed text-ink-soft">
            {reply.body}
          </Prose>
          {onUse && (
            <div className="col-start-2">
              <UseAsPending
                body={reply.body}
                pending={pending}
                onUse={() => onUse(reply.body)}
              />
            </div>
          )}
        </li>
      ))}
    </ol>
  );
}

type RepliesProps = {
  pending: PendingRequest | undefined;
  replies: ReplyView[];
  /** Offered in a peer review: this turn, as the thread's pending comment. */
  onUse?: (body: string) => Promise<boolean>;
};
