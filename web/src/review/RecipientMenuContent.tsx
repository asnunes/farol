import type { ReactNode } from "react";
import { Plus, Settings2 } from "lucide-react";
import {
  DropdownMenuItem,
  DropdownMenuContent,
} from "@/components/ui/dropdown-menu";
import type { Destination } from "@/hooks/useRecipients";
import { RecipientItems } from "./RecipientItems";

export function RecipientMenuContent({
  choice,
  onConnect,
  onConfigure,
  children,
}: RecipientMenuContentProps) {
  const hasProviders = choice.options.some(
    (o) => o.recipient.kind === "independent",
  );

  return (
    <DropdownMenuContent align="end" className="w-60 max-w-[calc(100vw-1rem)]">
      {onConnect && (
        <DropdownMenuItem
          className="flex-row items-center gap-2"
          onSelect={onConnect}
        >
          <Plus className="size-4" />
          Connect original session
        </DropdownMenuItem>
      )}
      <RecipientItems choice={choice} />
      {!hasProviders && onConfigure && (
        <DropdownMenuItem
          className="flex-row items-center gap-2"
          onSelect={onConfigure}
        >
          <Settings2 className="size-4" />
          Configure providers
        </DropdownMenuItem>
      )}
      {children}
    </DropdownMenuContent>
  );
}

type RecipientMenuContentProps = {
  choice: Destination;
  onConnect?: () => void;
  onConfigure?: () => void;
  children?: ReactNode;
};
