import { useContext } from "react";
import { ChevronDown } from "lucide-react";
import { RecipientItems } from "./RecipientItems";
import { ReviewRecipients } from "@/hooks/useRecipients";
import { Button } from "@/components/ui/button";
import { DropdownMenu, DropdownMenuTrigger, DropdownMenuContent } from "@/components/ui/dropdown-menu";
import type { Recipient } from "@/wire/Recipient";

/** Choosing an item submits just this request. Nothing here edits Settings. */
export function RecipientMenu({ label, onChoose, disabled, standalone }: RecipientMenuProps) {
  const options = useContext(ReviewRecipients);
  if (!options.length) return null;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          size="xs"
          variant={standalone ? "outline" : "ghost"}
          disabled={disabled}
          className={standalone ? "gap-1" : "h-6 w-5 px-0 text-ink-muted"}
          aria-label={`${label}: choose destination`}
          title={`${label}: choose destination`}
        >
          {standalone && label}
          <ChevronDown className="size-3.5" aria-hidden="true" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="min-w-52">
        <RecipientItems onChoose={onChoose} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

type RecipientMenuProps = {
  label: string;
  onChoose: (recipient: Recipient) => void;
  disabled?: boolean;
  standalone?: boolean;
};
