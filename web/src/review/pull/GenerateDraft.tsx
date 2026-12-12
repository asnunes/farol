import type { Destination } from "@/hooks/useRecipients";
import { RecipientMenu } from "@/review/RecipientMenu";
import type { Recipient } from "@/wire/Recipient";
import { Sparkles } from "lucide-react";
import { LoadingButton } from "@/components/ui/loading-button";

/** Ask the agent for the pull request's title and description, following the
 * instruction in Settings. Shows that it was asked until the draft lands. */
export function GenerateDraft({
  agent,
  choice,
  requesting,
  onGenerate,
}: GenerateDraftProps) {
  return (
    <div className="inline-flex items-center gap-1.5">
      <RecipientMenu choice={choice} disabled={requesting} />
      {agent && (
        <LoadingButton
          size="xs"
          variant="outline"
          className="generate-pull gap-1"
          loading={requesting}
          loadingLabel="Drafting…"
          onClick={() => onGenerate(...choice.to)}
        >
          <Sparkles className="size-3.5" aria-hidden="true" />
          Generate
        </LoadingButton>
      )}
    </div>
  );
}

type GenerateDraftProps = {
  choice: Destination;
  agent: string | null;
  requesting: boolean;
  onGenerate: (recipient?: Recipient) => void;
};
