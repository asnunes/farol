import { PanelLeft, PanelLeftClose } from "lucide-react";
import { Button } from "@/components/ui/button";
import { MOD } from "@/hooks/useShortcuts";
import type { Ref } from "react";

/** Show or hide the sidebar, for the reader who wants the width back. */
export function SidebarToggle({
  open,
  onToggle,
  toggleRef,
}: SidebarToggleProps) {
  const what = `${open ? "Hide" : "Show"} the sidebar — ${MOD}B`;

  return (
    <Button
      ref={toggleRef}
      variant="ghost"
      size="icon-xs"
      className="sidebartoggle shrink-0 text-faint hover:bg-transparent hover:text-ink max-md:size-9"
      aria-expanded={open}
      aria-label={what}
      title={what}
      onClick={onToggle}
    >
      {open ? (
        <PanelLeftClose className="size-4" aria-hidden="true" />
      ) : (
        <PanelLeft className="size-4" aria-hidden="true" />
      )}
    </Button>
  );
}

type SidebarToggleProps = {
  open: boolean;
  onToggle: () => void;
  toggleRef: Ref<HTMLButtonElement>;
};
