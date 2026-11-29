import { HarnessMark } from "@/components/HarnessMark";
import { Prose } from "@/review/Prose";
import { UseAsPending } from "./UseAsPending";
import type { ReplyView } from "@/api";

/** The turns after the question, each signed by who wrote it. */
export function Replies({ replies, onUse }: RepliesProps) {
  return (
    <ol className="replies flex flex-col gap-2">
      {replies.map((reply, i) => (
        <li
          key={i}
          className={
            reply.from === "agent"
              ? "reply agent flow-root border-l-2 border-comment-ink pl-3"
              : "reply reviewer border-l-2 border-rule-strong pl-3"
          }
        >
          {/* An agent's turn signed by its mark, the same one its wait shows,
              set into the first line the way a newspaper sets a drop cap: the
              lines after it take the whole width, and no line is spent on the
              mark alone. The reviewer's turn is signed by name. */}
          {reply.from === "agent" ? (
            <span className="who float-left mt-[0.2rem] mr-1.5">
              <HarnessMark harness={reply.name} />
            </span>
          ) : (
            <span className="who block font-mono text-xs text-comment-ink">{reply.name}</span>
          )}
          <Prose className="body font-sans text-sm leading-relaxed text-ink-soft">{reply.body}</Prose>
          {onUse && <UseAsPending onUse={() => onUse(reply.body)} />}
        </li>
      ))}
    </ol>
  );
}

type RepliesProps = {
  replies: ReplyView[];
  /** Offered in a peer review: this turn, as the thread's pending comment. */
  onUse?: (body: string) => Promise<boolean>;
};
