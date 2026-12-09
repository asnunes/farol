import { useState } from "react";
import { useRecipientLabel } from "@/hooks/useRecipients";
import { RecipientMenu } from "@/review/RecipientMenu";
import type { Recipient } from "@/wire/Recipient";
import { HarnessMark } from "@/components/HarnessMark";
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
  const labelFor = useRecipientLabel();
  const [sentTo, setSentTo] = useState<string | null>(null);

  function send(...to: [Recipient?]) {
    setSentTo(labelFor(to[0], agent));
    onGenerate(...to);
  }

  return (
    <div className="agent-split inline-flex items-center">
      {agent && (
        <LoadingButton
          size="xs"
          variant="outline"
          className="generate-pull gap-1"
          loading={requesting || asked}
          loadingLabel={
            <>
              {requesting ? "Asking" : "Asked"}{" "}
              <HarnessMark harness={sentTo ?? agent} className="text-current" />
            </>
          }
          title={`Ask ${agent} for the title and description, following the instruction in Settings`}
          onClick={() => send()}
        >
          <Sparkles className="size-3.5" aria-hidden="true" />
          Generate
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
