import { useId } from "react";
import { AgentTargetPicker } from "./AgentTargetPicker";
import type { Drafts } from "@/hooks/useDrafts";
import type { AgentDraft } from "@/api";
import type { ActionView } from "@/wire/ActionView";
import type { AgentTarget } from "@/wire/AgentTarget";
import type { ProviderChoice } from "./ProviderSelect";

export function AgentActionRow({
  action,
  providers,
  drafts,
  busy,
}: AgentActionRowProps) {
  const heading = useId();
  const draft = drafts.get(action.id);
  const target = draft?.target ?? action.target;
  const error = drafts.error(action.id) ?? (!draft && action.diagnostic);

  function change(next: AgentTarget) {
    if (sameChoice(action.target, next)) drafts.unset(action.id);
    else drafts.set({ key: action.id, target: next });
  }

  return (
    <fieldset aria-labelledby={heading} disabled={busy} className="py-4">
      <h3 id={heading} className="mb-2 text-sm font-semibold text-ink">
        {action.label}
      </h3>
      <AgentTargetPicker
        actionLabel={action.label}
        target={target}
        providers={providers}
        busy={busy}
        onChange={change}
      />
      {error && (
        <p role="alert" className="mt-2 text-sm text-del-ink">
          {error}
        </p>
      )}
    </fieldset>
  );
}

function sameChoice(a: AgentTarget, b: AgentTarget): boolean {
  if (a.kind === "origin" || b.kind === "origin") return a.kind === b.kind;

  return (
    a.provider === b.provider &&
    a.options.model === b.options.model &&
    a.options.effort === b.options.effort &&
    a.options.manual === b.options.manual
  );
}

type AgentActionRowProps = {
  action: ActionView;
  providers: ProviderChoice[];
  drafts: Drafts<AgentDraft>;
  busy: boolean;
};
