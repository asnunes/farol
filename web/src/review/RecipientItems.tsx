import { useContext } from "react";
import { Monitor } from "lucide-react";
import { ReviewRecipients } from "@/hooks/useRecipients";
import { HarnessMark } from "@/components/HarnessMark";
import { DropdownMenuItem } from "@/components/ui/dropdown-menu";
import type { Recipient } from "@/wire/Recipient";
export function RecipientItems({ onChoose }: RecipientItemsProps) {
  const options = useContext(ReviewRecipients);
  if (!options.length) return null;
  return (
    <>
      <div className="px-2 py-1 text-xs text-ink-muted">Send once to</div>
      {options.map(({ recipient, label }) => (
        <DropdownMenuItem
          key={recipient.kind === "origin" ? "origin" : "provider:" + recipient.provider}
          className="flex-row items-center gap-2"
          onSelect={() => onChoose(recipient)}
        >
          {recipient.kind === "origin" ? (
            <Monitor className="size-3.5" />
          ) : (
            <span aria-hidden="true">
              <HarnessMark harness={label} />
            </span>
          )}
          <span>{label}</span>
          {recipient.kind === "independent" && (
            <span className="ml-auto pl-2 text-xs text-ink-muted">Independent</span>
          )}
        </DropdownMenuItem>
      ))}
    </>
  );
}

type RecipientItemsProps = { onChoose: (recipient: Recipient) => void };
