import { ChevronDown } from "lucide-react";
import { RecipientItems } from "./RecipientItems";
import { useAlternatives } from "@/hooks/useRecipients";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuTrigger,
  DropdownMenuContent,
} from "@/components/ui/dropdown-menu";
import type { Recipient } from "@/wire/Recipient";

/** Choosing an item submits just this request. Nothing here edits Settings. */
export function RecipientMenu({
  label,
  onChoose,
  disabled,
  standalone,
  action = "thread.answer",
}: RecipientMenuProps) {
  const options = useAlternatives(action);

  if (!options.length) return null;

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          size="xs"
          variant={standalone ? "outline" : "ghost"}
          disabled={disabled}
          className={
            standalone
              ? "gap-1"
              : "agent-menu-trigger h-6 w-6 rounded-l-none border-l px-0"
          }
          aria-label={`${label}: choose destination`}
          title={`${label}: choose destination`}
        >
          {standalone && label}
          <ChevronDown className="size-3.5" aria-hidden="true" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        sideOffset={4}
        className="w-60 max-w-[calc(100vw-1rem)]"
      >
        <RecipientItems action={action} onChoose={onChoose} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

type RecipientMenuProps = {
  label: string;
  action?: string;
  onChoose: (recipient: Recipient) => void;
  disabled?: boolean;
  standalone?: boolean;
};
