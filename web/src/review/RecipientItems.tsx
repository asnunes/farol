import { useContext } from "react";
import { Check, Settings } from "lucide-react";
import { HarnessMark } from "@/components/HarnessMark";
import { DropdownMenuItem } from "@/components/ui/dropdown-menu";
import { OpenAgentSettings, type Destination } from "@/hooks/useRecipients";
import { modelSummary } from "@/lib/modelSummary";

export function RecipientItems({ choice }: RecipientItemsProps) {
  const open = useContext(OpenAgentSettings);

  return (
    <>
      {choice.options.map((option) => {
        const { recipient, label, harness, model, effort } = option;

        const provider =
          recipient.kind === "independent" ? recipient.provider : null;

        const selected = option === choice.selected;

        return (
          <div
            key={provider ? "provider:" + provider : "origin"}
            className={
              provider
                ? "flex items-center"
                : "flex items-center border-b border-rule pb-1 mb-1"
            }
          >
            <DropdownMenuItem
              className="min-w-0 flex-1 flex-row items-center gap-2"
              title={label}
              role="menuitemradio"
              aria-checked={selected}
              onSelect={() => choice.choose(option)}
            >
              <HarnessMark harness={harness} />
              <span className="min-w-0 flex-1 break-words">
                {provider ? (
                  <>
                    {label !== harness && (
                      <span className="block text-xs text-ink-muted">
                        {label}
                      </span>
                    )}
                    {modelSummary(model, effort)}
                  </>
                ) : (
                  "Original session"
                )}
              </span>
              {selected && (
                <Check className="size-3.5 shrink-0" aria-hidden="true" />
              )}
            </DropdownMenuItem>
            {provider && open && (
              <DropdownMenuItem
                aria-label={`Configure ${label}`}
                title={`Configure ${label}`}
                className="items-center justify-center text-ink-muted"
                onSelect={() => open(`${choice.domain}:${provider}`)}
              >
                <Settings className="size-3.5" />
              </DropdownMenuItem>
            )}
          </div>
        );
      })}
    </>
  );
}
type RecipientItemsProps = { choice: Destination };
