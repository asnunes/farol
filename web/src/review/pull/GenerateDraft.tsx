import { useState } from "react";
import { useDefaultRecipient, useRecipientLabel } from "@/hooks/useRecipients";
import { RecipientMark } from "@/review/RecipientMark";
import { RecipientMenu } from "@/review/RecipientMenu";
import type { Recipient } from "@/wire/Recipient";
import { Sparkles } from "lucide-react";
import { LoadingButton } from "@/components/ui/loading-button";

/** Ask the agent for the pull request's title and description, following the
 * instruction in Settings. Shows that it was asked until the draft lands. */
export function GenerateDraft({
  agent,
  requesting,
  asked,
  onGenerate,
}: GenerateDraftProps) {
  const destination = useDefaultRecipient("pull.draft");
  const labelFor = useRecipientLabel();
  const [sentTo, setSentTo] = useState<string | null>(null);

  function send(...to: [Recipient?]) {
    setSentTo(labelFor(to[0], destination?.label ?? agent));
    onGenerate(...to);
  }

  return (
    <div className="agent-split inline-flex items-center">
      {(agent || ((requesting || asked) && sentTo)) && (
        <LoadingButton
          size="xs"
          variant="outline"
          className="generate-pull gap-1"
          loading={requesting || asked}
          loadingLabel={
            <>
              {requesting ? "Requesting draft from" : "Waiting for draft from"}{" "}
              {sentTo ?? agent}
            </>
          }
          title={`Ask ${requesting || asked ? (sentTo ?? agent) : agent} for the title and description`}
          onClick={() => send()}
        >
          <Sparkles className="size-3.5" aria-hidden="true" />
          Generate{agent && <RecipientMark agent={agent} action="pull.draft" />}
        </LoadingButton>
      )}
      <RecipientMenu
        action="pull.draft"
        label="Generate draft"
        standalone={!agent}
        disabled={requesting || asked}
        onChoose={(to) => send(to)}
      />
    </div>
  );
}

type GenerateDraftProps = {
  agent: string | null;
  requesting: boolean;
  asked: boolean;
  onGenerate: (recipient?: Recipient) => void;
};
