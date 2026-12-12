import { HarnessMark } from "@/components/HarnessMark";
import { DropdownMenuItem } from "@/components/ui/dropdown-menu";
import { useAlternatives } from "@/hooks/useRecipients";
import { modelSummary } from "@/lib/modelSummary";
import type { Recipient } from "@/wire/Recipient";

export function RecipientItems({
  onChoose,
  action,
  disabled,
}: RecipientItemsProps) {
  const options = useAlternatives(action);
  const origin = options.find((o) => o.recipient.kind === "origin");
  const providers = options.filter((o) => o.recipient.kind === "independent");

  return (
    <>
      {origin && (
        <DropdownMenuItem
          disabled={disabled}
          className="flex-row items-center gap-2"
          onSelect={() => onChoose(origin.recipient)}
        >
          <HarnessMark harness={origin.harness} /> Original session
        </DropdownMenuItem>
      )}
      {providers.length > 0 && (
        <div className="px-2 py-1 text-xs text-ink-muted">Independent</div>
      )}
      {providers.map(({ recipient, label, harness, model, effort }) => (
        <DropdownMenuItem
          key={recipient.kind === "independent" ? recipient.provider : "origin"}
          disabled={disabled}
          className="flex-row items-center gap-2"
          title={label}
          onSelect={() => onChoose(recipient)}
        >
          <HarnessMark harness={harness} />
          <span className="grid min-w-0 gap-0.5">
            {label !== harness && (
              <span className="break-words font-medium">{label}</span>
            )}
            <span className="break-words text-xs text-ink-soft">
              {modelSummary(model, effort)}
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
  disabled?: boolean;
};
