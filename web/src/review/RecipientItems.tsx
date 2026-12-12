import { loginLabel } from "@/hooks/useProviderLogins";
import { Monitor } from "lucide-react";
import { useAlternatives } from "@/hooks/useRecipients";
import { HarnessMark } from "@/components/HarnessMark";
import { DropdownMenuItem } from "@/components/ui/dropdown-menu";
import type { Recipient } from "@/wire/Recipient";
import { modelSummary } from "@/lib/modelSummary";

export function RecipientItems({ onChoose, action }: RecipientItemsProps) {
  const options = useAlternatives(action);

  if (!options.length) return null;

  return (
    <>
      <div className="px-2 py-1 text-xs text-ink-muted">Send once to</div>
      {options.map(({ recipient, label, harness, model, effort, login }) => (
        <DropdownMenuItem
          key={
            recipient.kind === "origin"
              ? "origin"
              : "provider:" + recipient.provider
          }
          className="flex-row items-center gap-2"
          onSelect={() => onChoose(recipient)}
        >
          {recipient.kind === "origin" ? (
            <Monitor className="size-3.5" />
          ) : (
            <span aria-hidden="true">
              <HarnessMark harness={harness} />
            </span>
          )}
          <span className="grid min-w-0 gap-0.5">
            <span className="break-words font-medium">
              {recipient.kind === "origin" ? "Original session" : label}
            </span>
            <span className="break-words text-xs text-ink-muted">
              {recipient.kind === "origin"
                ? `${harness} · Linked · Activity unknown`
                : `Independent · ${loginLabel(login)} · ${modelSummary(model, effort)}`}
            </span>
          </span>
        </DropdownMenuItem>
      ))}
    </>
  );
}

type RecipientItemsProps = {
  action: string;
  onChoose: (recipient: Recipient) => void;
};
