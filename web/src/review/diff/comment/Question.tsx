import { Button } from "@/components/ui/button";
import { Prose } from "@/review/Prose";
import { Close } from "./Close";
import { Copy } from "./Copy";
import { Queued } from "./Queued";
import { Send } from "./Send";
import { UseAsPending } from "./UseAsPending";
import { span } from "./quoted";
import { linesOf } from "@/api";
import type { DrawnThreadActions } from "@/hooks/useComments";
import type { CommentView } from "@/api";

/** The line a thread opens on: where it is, what was asked, and what can be
 * done to the thread as a whole — send it, copy it, close it, fold it. */
export function Question({ comment, actions, minimized, offerUse }: QuestionProps) {
  const lines = linesOf(comment);

  return (
    <div className="flex items-start gap-2 md:gap-3">
      {/* Where on the code it is. A thread on a lens or a block's text sits
          right under that text, and a word standing in for a place only took
          room from the question. */}
      {lines && (
        <span className="lbl mt-0.5 shrink-0 font-mono text-xs text-comment-ink">{span(lines, "–")}</span>
      )}

      <div className="min-w-0 flex-1">
        {minimized ? (
          <p className="body truncate font-sans text-sm text-ink-muted">{comment.body}</p>
        ) : (
          <Prose className="body font-sans text-sm leading-relaxed text-ink-soft">{comment.body}</Prose>
        )}
        {offerUse && !minimized && (
          <UseAsPending onUse={() => actions.writePending(comment.id, comment.body)} />
        )}
      </div>

      <div className="acts flex shrink-0 items-center gap-0.5">
        {comment.waiting?.stage === "queued" ? (
          <Queued waiting={comment.waiting} onSendAnyway={() => void actions.sendAnyway(comment.id)} />
        ) : (
          actions.agent && <Send comment={comment} agent={actions.agent} actions={actions} held={held(comment)} />
        )}
        <Copy comment={comment} />
        <Close comment={comment} actions={actions} />
        {/* Folds the thread to its question, for a reader who is done with it
            for now; the activity box opens it again when something arrives. */}
        <Button
          variant="ghost"
          size="icon-xs"
          className="minimize font-mono text-comment-faint hover:bg-sunken hover:text-comment-ink"
          aria-label={minimized ? "Expand this thread" : "Minimize this thread"}
          aria-expanded={!minimized}
          title={minimized ? "Expand this thread" : "Minimize this thread"}
          onClick={() => actions.toggleMinimized(comment.id)}
        >
          {minimized ? "+" : "–"}
        </Button>
      </div>
    </div>
  );
}

/** Why Send has nothing to do, or null when it has.
 *
 * Sending again what the agent already has, or already answered, would only
 * hand it the same conversation twice. Something new to say goes through
 * Reply & send, which is always there. */
function held(comment: CommentView): string | null {
  if (comment.waiting) return `Already sent to ${comment.waiting.on} — waiting for it`;
  if (comment.answerNotice) return null;
  const last = comment.replies[comment.replies.length - 1];
  if (last?.from === "agent") return `${last.name} answered — reply to continue`;
  return null;
}

type QuestionProps = {
  comment: CommentView;
  actions: DrawnThreadActions;
  minimized: boolean;
  /** Whether the question itself may become the pending comment. */
  offerUse: boolean;
};
