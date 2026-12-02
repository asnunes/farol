import { useId } from "react";
import { ChevronDown } from "lucide-react";
import type { Drafts } from "@/hooks/useDrafts";
import type { AgentDraft } from "./AgentsSection";
import type { ActionView } from "@/wire/ActionView";
import type { AgentTarget } from "@/wire/AgentTarget";
import type { ModelOptions } from "@/wire/ModelOptions";
import type { ProviderView } from "@/wire/ProviderView";

export function AgentActionRow({ action, providers, drafts, busy }: AgentActionRowProps) {
  const heading = useId();
  const target = drafts.get(action.id)?.target ?? action.target;
  const instance = target.kind === "independent" ? target : null;
  const provider = providers.find((p) => p.id === instance?.provider);
  const options = instance?.options;
  const models = provider?.catalog.models ?? [];
  const model = models.find((m) => (options?.model ? m.id === options.model : m.providerDefault));
  const error = drafts.error(action.id) ?? (!drafts.get(action.id) && action.diagnostic);

  function change(next: AgentTarget) {
    if (sameChoice(action.target, next)) drafts.unset(action.id);
    else drafts.set({ key: action.id, target: next });
  }
  function configure(next: ModelOptions) {
    if (instance) change({ ...instance, options: next });
  }

  return (
    <fieldset aria-labelledby={heading} disabled={busy} className="py-5">
      <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-2">
        <h3 id={heading} className="text-sm font-semibold text-ink">
          {action.label}
        </h3>
        <label className="relative inline-flex max-w-full items-center text-comment-ink">
          <span className="sr-only">Default destination</span>
          <select
            className="max-w-full cursor-pointer appearance-none rounded-sm bg-transparent py-1 pl-1 pr-5 text-sm font-medium focus-visible:outline-highlight"
            value={instance?.provider ?? ""}
            onChange={(e) =>
              change(
                e.target.value
                  ? {
                      kind: "independent",
                      provider: e.target.value,
                      options: { model: null, effort: null, manual: false },
                    }
                  : { kind: "origin" },
              )
            }
          >
            <option value="">Original session</option>
            {instance && !provider && <option value={instance.provider}>{instance.provider} (missing)</option>}
            {providers.map((p) => (
              <option key={p.id} value={p.id} disabled={!p.available}>
                {p.label}
                {!p.available && " (unavailable)"}
              </option>
            ))}
          </select>
          <ChevronDown aria-hidden="true" className="pointer-events-none absolute right-0 size-3.5" />
        </label>
      </div>
      {instance && options && (
        <div className="mt-3 flex flex-wrap items-center gap-x-5 gap-y-2 text-xs">
          <label className="flex min-w-0 items-center gap-2 text-ink-muted">
            Model
            <select
              className={field}
              value={options.manual ? "manual" : options.model ? "model:" + options.model : ""}
              onChange={(e) =>
                configure({
                  model: e.target.value === "manual" ? "" : e.target.value.slice(6) || null,
                  manual: e.target.value === "manual",
                  effort: null,
                })
              }
            >
              <option value="">Provider default</option>
              {!options.manual && options.model && !model && (
                <option value={"model:" + options.model}>{options.model} (unlisted)</option>
              )}
              {models
                .filter((m) => !m.providerDefault)
                .map((m) => (
                  <option key={m.id} value={"model:" + m.id}>
                    {m.label}
                  </option>
                ))}
              <option value="manual">Enter model ID…</option>
            </select>
          </label>
          {options.manual && (
            <label className="flex items-center gap-2 text-ink-muted">
              Manual model ID
              <input
                className={field}
                value={options.model ?? ""}
                onChange={(e) => configure({ model: e.target.value, manual: true, effort: null })}
              />
            </label>
          )}
          <label className="flex items-center gap-2 text-ink-muted">
            Effort
            <select
              className={field}
              disabled={!model?.efforts.length && !options.effort}
              value={options.effort ?? ""}
              onChange={(e) => configure({ ...options, effort: e.target.value || null })}
            >
              <option value="">Provider default</option>
              {options.effort && !model?.efforts.includes(options.effort) && (
                <option value={options.effort}>{options.effort} (unsupported)</option>
              )}
              {model?.efforts.map((e) => (
                <option key={e}>{e}</option>
              ))}
            </select>
          </label>
        </div>
      )}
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
const field = "min-w-0 max-w-full rounded border border-rule bg-surface px-2 py-1 text-sm text-ink";
type AgentActionRowProps = {
  action: ActionView;
  providers: ProviderView[];
  drafts: Drafts<AgentDraft>;
  busy: boolean;
};
