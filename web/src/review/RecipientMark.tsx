import { Link2 } from "lucide-react";
import { HarnessMark } from "@/components/HarnessMark";
import { useDefaultRecipient } from "@/hooks/useRecipients";

export function RecipientMark({ agent, action }: RecipientMarkProps) {
  const option = useDefaultRecipient(action);
  const original = option?.recipient.kind === "origin";

  return (
    <span aria-hidden="true" className="inline-flex items-center gap-1">
      {original && <Link2 className="size-3.5" />}
      <HarnessMark
        harness={option?.harness ?? agent}
        className="text-current"
      />
    </span>
  );
}

type RecipientMarkProps = { agent: string; action?: string };
