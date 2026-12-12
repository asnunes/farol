import { Button } from "@/components/ui/button";
import { Prose } from "@/review/Prose";
import { Close } from "./Close";
import { Copy } from "./Copy";
import { Status } from "./Status";
import { Queued } from "./Queued";
import { Send } from "./Send";
import { UseAsPending } from "./UseAsPending";
import { span } from "./quoted";
import { linesOf } from "@/api";
import type { DrawnThreadActions } from "@/hooks/useComments";
import type { CommentView } from "@/api";

/** The line a thread opens on: where it is, what was asked, and what can be
 * done to the thread as a whole — send it, copy it, close it, fold it. */
export function Question({
  comment,
  actions,
  minimized,
  sending,
  offerUse,
}: QuestionProps) {
  const lines = linesOf(comment);

  return (
    <div className="flex flex-wrap items-start gap-2 md:gap-3">
      {/* Where on the code it is. A thread on a lens or a block's text sits
          right under that text, and a word standing in for a place only took
          room from the question. */}
      {lines && (
        <span className="lbl mt-0.5 shrink-0 font-mono text-xs text-comment-ink">
          {span(lines, "–")}
        </span>
      )}

      <div className="min-w-[min(12rem,100%)] flex-1">
        {minimized ? (
          <p className="body truncate font-sans text-sm text-ink-muted">
            {comment.body}
          </p>
        ) : (
          <Prose className="body font-sans text-sm leading-relaxed text-ink-soft">
            {comment.body}
          </Prose>
        )}
        {offerUse && !minimized && (
          <UseAsPending
            body={comment.body}
            pending={actions.pendingFor(comment.id)}
            onUse={() => actions.writePending(comment.id, comment.body)}
          />
        )}
      </div>

      <div className="acts ml-auto flex max-w-full flex-wrap items-center gap-0.5">
        {comment.waiting?.stage === "queued" ? (
          <Queued waiting={comment.waiting} />
        ) : minimized && comment.waiting ? (
          <Status waiting={comment.waiting} />
        ) : (
          canSend(comment) && (
            <Send
              comment={comment}
              agent={actions.agent}
              actions={actions}
              pending={sending}
            />
          )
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

function canSend(comment: CommentView): boolean {
  if (comment.waiting) return false;

  return (
    Boolean(comment.answerNotice) || comment.replies.at(-1)?.from !== "agent"
  );
}

type QuestionProps = {
  comment: CommentView;
  actions: DrawnThreadActions;
  minimized: boolean;
  sending: boolean;
  /** Whether the question itself may become the pending comment. */
  offerUse: boolean;
};
