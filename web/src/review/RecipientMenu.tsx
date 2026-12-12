import { useContext, useEffect, useState, type ReactNode } from "react";
import { ChevronDown, Plus, Settings2 } from "lucide-react";
import { RecipientItems } from "./RecipientItems";
import { ConnectSession } from "./ConnectSession";
import { OpenAgentSettings, type Destination } from "@/hooks/useRecipients";
import { HarnessMark } from "@/components/HarnessMark";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuTrigger,
  DropdownMenuItem,
  DropdownMenuContent,
} from "@/components/ui/dropdown-menu";

export function RecipientMenu({
  choice,
  disabled,
  children,
}: RecipientMenuProps) {
  const open = useContext(OpenAgentSettings);
  const { domain, options, selected, choose } = choice;
  const [connecting, setConnecting] = useState(false);
  const origin = options.find((o) => o.recipient.kind === "origin");
  const canConnect = domain === "ask" && !origin;

  useEffect(() => {
    if (!connecting || !origin) return;
    choose(origin);
    setConnecting(false);
  }, [connecting, origin, choose]);

  if (!selected && !open && !children) return null;
  if (!selected && !canConnect && !children)
    return (
      <Button size="xs" variant="outline" onClick={() => open?.("providers")}>
        Configure providers
      </Button>
    );

  const name =
    selected?.recipient.kind === "origin"
      ? "Original"
      : (selected?.model ?? "Default");

  return (
    <>
      <DropdownMenu>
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
                <HarnessMark
                  harness={selected.harness}
                  className="text-current"
                />
                <span className="max-w-36 truncate">{name}</span>
              </>
            ) : (
              "Connect agent"
            )}
            <ChevronDown className="size-3 opacity-75" aria-hidden="true" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="end"
          className="w-60 max-w-[calc(100vw-1rem)]"
        >
          {canConnect && (
            <DropdownMenuItem
              className="flex-row items-center gap-2"
              onSelect={() => setConnecting(true)}
            >
              <Plus className="size-4" />
              Connect original session
            </DropdownMenuItem>
          )}
          <RecipientItems choice={choice} />
          {!options.some((o) => o.recipient.kind === "independent") && open && (
            <DropdownMenuItem
              className="flex-row items-center gap-2"
              onSelect={() => open("providers")}
            >
              <Settings2 className="size-4" />
              Configure providers
            </DropdownMenuItem>
          )}
          {children}
        </DropdownMenuContent>
      </DropdownMenu>
      {connecting && <ConnectSession onClose={() => setConnecting(false)} />}
    </>
  );
}
type RecipientMenuProps = {
  choice: Destination;
  disabled?: boolean;
  children?: ReactNode;
};
