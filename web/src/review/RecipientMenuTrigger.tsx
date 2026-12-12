import { ChevronDown } from "lucide-react";
import { HarnessMark } from "@/components/HarnessMark";
import { Button } from "@/components/ui/button";
import { DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import type { RecipientOption } from "@/wire/RecipientOption";

export function RecipientMenuTrigger({
  selected,
  disabled,
}: RecipientMenuTriggerProps) {
  const name =
    selected?.recipient.kind === "origin"
      ? "Original"
      : (selected?.model ?? "Default");

  return (
    <DropdownMenuTrigger asChild>
      <Button
        type="button"
        size="xs"
        variant={selected ? "ghost" : "outline"}
        className={
          selected
            ? "min-w-0 gap-1.5 font-normal text-ink-muted hover:bg-ink/5 hover:text-ink"
            : "min-w-0 gap-1.5 bg-surface"
        }
        disabled={disabled}
        aria-label={
          selected
            ? `Choose agent · ${selected.label} · ${name}`
            : "Connect agent"
        }
        title={selected?.label}
      >
        {selected ? (
          <>
            <HarnessMark harness={selected.harness} className="text-current" />
            <span className="max-w-36 truncate">{name}</span>
          </>
        ) : (
          "Connect agent"
        )}
        <ChevronDown className="size-3 opacity-75" aria-hidden="true" />
      </Button>
    </DropdownMenuTrigger>
  );
}

type RecipientMenuTriggerProps = {
  selected?: RecipientOption;
  disabled?: boolean;
};
