import { Button } from "@/components/ui/button";
import type { ReactNode } from "react";

export function GapButton({ label, onPull, children }: GapButtonProps) {
  return (
    <Button
      size="icon-xs"
      variant="ghost"
      className="text-faint hover:bg-surface hover:text-ink"
      aria-label={label}
      title={label}
      onClick={() => void onPull()}
    >
      {children}
    </Button>
  );
}

type GapButtonProps = {
  label: string;
  onPull: () => void;
  children: ReactNode;
};
