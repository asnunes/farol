import { useContext } from "react";
import { ChevronDown, Link2Off, Settings2 } from "lucide-react";
import { RecipientItems } from "./RecipientItems";
import {
  OpenAgentSettings,
  useAlternatives,
  useOrigin,
} from "@/hooks/useRecipients";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuTrigger,
  DropdownMenuItem,
  DropdownMenuContent,
} from "@/components/ui/dropdown-menu";
import type { Recipient } from "@/wire/Recipient";

/** A destination applies only to the current message. */
export function RecipientMenu({
  label,
  onChoose,
  disabled,
  standalone,
  empty,
  action = "thread.answer",
}: RecipientMenuProps) {
  const options = useAlternatives(action);
  const open = useContext(OpenAgentSettings);
  const origin = useOrigin();
  const disconnected = !origin && action === "thread.answer" && open !== null;

  if (!options.length && !disconnected) return null;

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
          title={
            disconnected ? "No session linked" : `${label}: choose destination`
          }
        >
          {disconnected && standalone && (
            <Link2Off className="size-3.5" aria-hidden="true" />
          )}
          {standalone && label}
          <ChevronDown className="size-3.5" aria-hidden="true" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        sideOffset={4}
        className="w-60 max-w-[calc(100vw-1rem)]"
      >
        {disconnected && (
          <div className="border-b border-rule px-2 py-1.5 text-xs text-ink-muted">
            <div className="flex items-center gap-2 font-medium text-ink-soft">
              <Link2Off className="size-3.5" />
              No session linked
            </div>
            Run <code>farol open</code> in your agent.
          </div>
        )}
        <RecipientItems action={action} onChoose={onChoose} disabled={empty} />
        {disconnected && (
          <DropdownMenuItem
            className="flex-row items-center gap-2"
            onSelect={open}
          >
            <Settings2 className="size-3.5" />
            Providers
          </DropdownMenuItem>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

type RecipientMenuProps = {
  label: string;
  action?: string;
  onChoose: (recipient: Recipient) => void;
  disabled?: boolean;
  empty?: boolean;
  standalone?: boolean;
};
