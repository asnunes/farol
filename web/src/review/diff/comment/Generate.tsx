import type { PendingRequest } from "@/hooks/usePending";
import type { Recipient } from "@/wire/Recipient";
import { useDestination } from "@/hooks/useRecipients";
import { RecipientMenu } from "@/review/RecipientMenu";
import { useId, useState } from "react";
import { Sparkles } from "lucide-react";
import { Button } from "@/components/ui/button";
import { LoadingButton } from "@/components/ui/loading-button";
import { DropdownMenuItem } from "@/components/ui/dropdown-menu";
import { Textarea } from "@/components/ui/textarea";

/** A one-off instruction belongs to the draft alongside its provider choice. */
export function Generate({ label, onGenerate, agent, pending }: GenerateProps) {
  const choice = useDestination("review-comment");
  const [asking, setAsking] = useState(false);
  const [note, setNote] = useState("");
  const busy = Boolean(pending);
  const field = useId();

  async function generate(instruction: string) {
    const took = await onGenerate(instruction, ...choice.to);

    if (took) {
      setAsking(false);
      setNote("");
    }
  }

  if (asking) {
    return (
      <div className="generate-with flex w-full flex-col gap-1.5 rounded-lg border border-rule-strong bg-surface px-3 py-2.5">
        <label htmlFor={field} className="font-sans text-xs text-ink-soft">
          {label === "Regenerate"
            ? "Instructions for the new pending comment"
            : "Instructions for this pending comment"}
        </label>
        <Textarea
          id={field}
          autoFocus
          className="resize-y border-rule-strong bg-surface font-sans text-sm text-ink"
          rows={2}
          placeholder="e.g. “shorter”, “suggest the env var version”"
          value={note}
          disabled={busy}
          onChange={(e) => setNote(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
              e.preventDefault();
              if (note.trim() && agent) void generate(note);
            }
            if (e.key === "Escape") {
              e.preventDefault();
              setAsking(false);
            }
          }}
        />
        <span className="font-sans text-xs text-faint">
          Added to your instruction from Settings{agent && " · ⌘↵ generates"}
        </span>
        <div className="flex gap-2">
          <span className="inline-flex items-center gap-1.5">
            <RecipientMenu choice={choice} disabled={busy} />
            {agent && (
              <LoadingButton
                size="xs"
                className="bg-comment-ink text-surface hover:bg-comment-ink/90"
                loading={pending?.kind === "generate"}
                loadingLabel="Generating…"
                disabled={!note.trim() || busy}
                onClick={() => void generate(note)}
              >
                {label === "Regenerate" ? "Regenerate" : "Generate"}
              </LoadingButton>
            )}
          </span>
          <Button
            size="xs"
            variant="ghost"
            className="text-ink-muted"
            onClick={() => setAsking(false)}
          >
            Cancel
          </Button>
        </div>
      </div>
    );
  }

  return (
    <div className="generate inline-flex items-center gap-1.5">
      <RecipientMenu choice={choice} disabled={busy}>
        {agent && (
          <DropdownMenuItem onSelect={() => setAsking(true)}>
            {label} with instructions…
          </DropdownMenuItem>
        )}
      </RecipientMenu>
      {agent && (
        <LoadingButton
          variant="outline"
          size="xs"
          loading={pending?.kind === "generate"}
          loadingLabel="Generating…"
          disabled={busy}
          onClick={() => void generate("")}
        >
          <Sparkles className="size-3.5" aria-hidden="true" />
          {label}
        </LoadingButton>
      )}
    </div>
  );
}

type GenerateProps = {
  pending: PendingRequest | undefined;
  /** "Generate pending comment", or "Regenerate" once there is one. */
  label: string;
  /** True once the agent took the request. */
  agent: string | null;
  onGenerate: (instruction: string, recipient?: Recipient) => Promise<boolean>;
};
