import { useThreadDestination } from "@/hooks/useRecipients";
import { RecipientMenu } from "@/review/RecipientMenu";
import { LoadingButton } from "@/components/ui/loading-button";
import type { CommentActions } from "@/hooks/useComments";
import type { CommentView } from "@/api";

export function Send({ comment, agent, actions, pending }: SendProps) {
  const choice = useThreadDestination();
  const name = choice.selected?.label ?? agent;

  return (
    <span className="ml-auto inline-flex max-w-full items-center gap-1.5 empty:hidden">
      <RecipientMenu choice={choice} disabled={pending} />
      {name && (
        <LoadingButton
          className="sender font-sans"
          variant="outline"
          size="xs"
          aria-label={pending ? undefined : `Send to ${name}`}
          loading={pending}
          loadingLabel="Sending…"
          onClick={() => void actions.send(comment.id, ...choice.to)}
        >
          Send
        </LoadingButton>
      )}
    </span>
  );
}

type SendProps = {
  comment: CommentView;
  pending: boolean;
  agent: string | null;
  actions: Pick<CommentActions, "send">;
};
