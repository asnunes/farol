import { useHasRecipients } from "@/hooks/useRecipients";
import { useState } from "react";
import { cn } from "@/lib/utils";
import { MessageSquareReply } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Generate } from "./Generate";
import { Pending } from "./Pending";
import { Replies } from "./Replies";
import { ReplyBox } from "./ReplyBox";
import { Stage } from "./Stage";
import { Status } from "./Status";
import { Send } from "./Send";
import type { DrawnThreadActions } from "@/hooks/useComments";
import type { CommentView, RemotePendingView } from "@/api";

/** Everything under the question: the turns, what the agent owes, the
 * thread's pending comment, and the way to take the next turn.
 *
 * Reply sits after the last turn, where the reader is when they decide to
 * answer — not up with the actions on the question. While an agent owes
 * something there is no turn to take: a reply then would land in the middle of
 * its work. */
export function Conversation({
  comment,
  actions,
  remote,
  sending,
  offerUse,
  under,
}: ConversationProps) {
  const [replying, setReplying] = useState(false);
  const hasRecipients = useHasRecipients("review-comment");

  const canSend =
    Boolean(comment.answerNotice) || comment.replies.at(-1)?.from !== "agent";

  const peer = actions.pendingOffered;

  return (
    // In under the question past its line label, so the turns read as answers
    // to it; with no label there is nothing to step past.
    <div className={cn("thread flex flex-col gap-2", under && "pl-6 md:pl-10")}>
      {comment.answerNotice && (
        <p role="status" className="text-xs text-comment-ink">
          {comment.answerNotice}
        </p>
      )}
      {comment.replies.length > 0 && (
        <Replies
          replies={comment.replies}
          pending={actions.pendingFor(comment.id)}
          onUse={
            offerUse
              ? (body) => actions.writePending(comment.id, body)
              : undefined
          }
        />
      )}
      {/* A queued thread says so on its question's line, with the way past. */}
      {comment.waiting && comment.waiting.stage !== "queued" && (
        <Status waiting={comment.waiting} />
      )}
      {comment.pending !== null && (
        <Pending
          id={comment.pending.id}
          thread={comment}
          remote={remote}
          actions={actions}
          busy={comment.waiting !== null || sending}
        />
      )}
      {replying ? (
        <ReplyBox
          active={actions.replying(comment.id)}
          agent={actions.agent}
          onReply={async (body, andSend, ...to) => {
            if (await actions.reply(comment.id, body, andSend, ...to))
              setReplying(false);
          }}
          onCancel={() => setReplying(false)}
        />
      ) : comment.waiting ? null : (
        <div className="foot flex flex-wrap items-center gap-1">
          {!sending && (
            <Button
              variant="outline"
              size="xs"
              className="opener h-6 px-2 font-sans"
              onClick={() => setReplying(true)}
            >
              <MessageSquareReply className="size-3.5" aria-hidden="true" />
              Reply
            </Button>
          )}
          {/* Once there is a pending comment, a new one is Regenerate, on the
              comment itself. */}
          {!sending &&
            peer &&
            (actions.pendingAgent || hasRecipients) &&
            comment.pending === null && (
              <Generate
                pending={actions.pendingFor(comment.id)}
                label="Generate pending comment"
                agent={actions.pendingAgent}
                onGenerate={(note, ...to) =>
                  actions.generate(comment.id, note, ...to)
                }
              />
            )}
          {canSend && (
            <Send
              comment={comment}
              agent={actions.agent}
              actions={actions}
              pending={sending}
            />
          )}
        </div>
      )}
      {peer && <Stage thread={comment} remote={remote} />}
    </div>
  );
}

type ConversationProps = {
  comment: CommentView;
  actions: DrawnThreadActions;
  /** The thread's pending comment as GitHub has it, once GitHub has answered. */
  remote: RemotePendingView | undefined;
  /** Whether a turn may become the pending comment. */
  offerUse: boolean;
  sending: boolean;
  /** Under a question with a line label to step past: a thread on code. */
  under: boolean;
};
