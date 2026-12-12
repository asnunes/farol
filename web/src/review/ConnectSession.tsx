import { Check, Copy, LoaderCircle } from "lucide-react";
import { Textarea } from "@/components/ui/textarea";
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
  const prompt = connectionPrompt();

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent className="border-rule bg-surface text-ink sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Connect original session</DialogTitle>
          <DialogDescription>
            Review this prompt, then paste it into the conversation you want to
            link.
          </DialogDescription>
        </DialogHeader>
        <Textarea
          readOnly
          aria-label="Connection prompt"
          value={prompt}
          className="max-h-[45dvh] min-w-0 resize-none overflow-y-auto border-rule bg-sunken font-mono text-sm leading-relaxed wrap-anywhere"
        />
        <Button className="justify-self-end" onClick={() => void copy(prompt)}>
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
