import { HarnessMark } from "@/components/HarnessMark";
import { Sparkles } from "lucide-react";
import { LoadingButton } from "@/components/ui/loading-button";

/** Ask the agent for the pull request's title and description, following the
 * instruction in Settings. Shows that it was asked until the draft lands. */
export function GenerateDraft({ agent, requesting, asked, onGenerate }: GenerateDraftProps) {
  return (
    <div>
      <LoadingButton
        size="xs"
        variant="outline"
        className="generate-pull gap-1"
        loading={requesting || asked}
        loadingLabel={
          <>
            {requesting ? "Asking" : "Asked"} <HarnessMark harness={agent} className="text-current" />
          </>
        }
        title={`Ask ${agent} for the title and description, following the instruction in Settings`}
        onClick={onGenerate}
      >
        <Sparkles className="size-3.5" aria-hidden="true" />
        Generate
      </LoadingButton>
    </div>
  );
}

type GenerateDraftProps = {
  agent: string;
  requesting: boolean;
  asked: boolean;
  onGenerate: () => void;
};
