import { Check, Copy, LoaderCircle } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { useCopy } from "@/hooks/useCopy";
import { connectionPrompt } from "@/lib/session";

export function ConnectSession({ onClose }: ConnectSessionProps) {
  const { copied, copy } = useCopy();

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent className="border-rule bg-surface text-ink sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>Connect original session</DialogTitle>
          <DialogDescription>
            Paste this prompt into the agent conversation that should answer
            questions about this review.
          </DialogDescription>
        </DialogHeader>
        <Button onClick={() => void copy(connectionPrompt())}>
          {copied ? <Check /> : <Copy />}
          {copied ? "Copied" : "Copy prompt"}
        </Button>
        <p
          role="status"
          className="flex items-center gap-2 text-xs text-ink-muted"
        >
          <LoaderCircle className="size-3.5 animate-spin" />
          Waiting for connection…
        </p>
      </DialogContent>
    </Dialog>
  );
}
type ConnectSessionProps = { onClose: () => void };
