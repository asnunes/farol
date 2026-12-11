import { CircleAlert } from "lucide-react";

export function Unsent({ agent, reply }: UnsentProps) {
  return (
    <p
      className="unsent flex items-center gap-1.5 font-sans text-xs text-comment-ink"
      role="status"
    >
      <CircleAlert className="size-3.5" aria-hidden="true" />
      {reply ? `Your reply was not sent to ${agent}.` : `Not sent to ${agent}.`}
    </p>
  );
}

type UnsentProps = {
  agent: string;
  reply: boolean;
};
