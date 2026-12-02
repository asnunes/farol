import type { Drafts } from "@/hooks/useDrafts";
import type { AgentDraft } from "./AgentsSection";
import type { ActionView } from "@/wire/ActionView";
import type { AgentTarget } from "@/wire/AgentTarget";
import type { ModelOptions } from "@/wire/ModelOptions";
import type { ProviderView } from "@/wire/ProviderView";

export function AgentActionRow({ action, providers, drafts, busy }: AgentActionRowProps) {
  const target = drafts.get(action.id)?.target ?? action.target;
  const independent = target.kind === "independent" ? target : null;
  const provider = providers.find((p) => p.id === independent?.provider);
  const options = independent?.options;
  const model = provider?.catalog.models.find((m) =>
    options?.model ? m.id === options.model : m.providerDefault,
  );
  const manual = options?.manual;
  const error = drafts.error(action.id) ?? (!drafts.get(action.id) && action.diagnostic);
  function change(next: AgentTarget) {
    if (sameChoice(action.target, next)) drafts.unset(action.id);
    else drafts.set({ key: action.id, target: next });
  }
  function configure(next: ModelOptions) {
    if (independent) change({ ...independent, options: next });
  }
  return (
    <fieldset disabled={busy} className="space-y-2 border-b border-rule pb-4">
      <legend className="mb-2 font-medium">{action.label}</legend>
      <div className="grid gap-3 sm:grid-cols-3">
        <label className="grid gap-1 text-xs">
          Run in
          <select
            className={field}
            value={independent ? independent.provider : ""}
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
            {independent && !provider && (
              <option value={independent.provider}>{independent.provider} (missing)</option>
            )}
            {providers.map((p) => (
              <option value={p.id} key={p.id} disabled={!p.available}>
                {p.label}
                {p.available ? "" : " (unavailable)"}
              </option>
            ))}
          </select>
        </label>
        <label className="grid gap-1 text-xs">
          Model
          <select
            className={field}
            disabled={!independent}
            value={manual ? "manual" : options?.model ? "model:" + options.model : ""}
            onChange={(e) =>
              configure({
                model: e.target.value === "manual" ? "" : e.target.value.slice(6) || null,
                effort: null,
                manual: e.target.value === "manual",
              })
            }
          >
            <option value="">{independent ? "Provider default" : "Session model"}</option>
            {!manual && options?.model && !model && (
              <option value={"model:" + options.model}>{options.model} (unlisted)</option>
            )}
            {provider?.catalog.models
              .filter((m) => !m.providerDefault)
              .map((m) => (
                <option key={m.id} value={"model:" + m.id}>
                  {m.label}
                </option>
              ))}
            <option value="manual">Enter model ID…</option>
          </select>
        </label>
        <label className="grid gap-1 text-xs">
          Effort
          <select
            className={field}
            disabled={!model?.efforts.length && !options?.effort}
            value={options?.effort ?? ""}
            onChange={(e) => options && configure({ ...options, effort: e.target.value || null })}
          >
            <option value="">{independent ? "Provider default" : "Session effort"}</option>
            {options?.effort && !model?.efforts.includes(options.effort) && (
              <option value={options.effort}>{options.effort} (unsupported)</option>
            )}
            {model?.efforts.map((e) => (
              <option key={e}>{e}</option>
            ))}
          </select>
        </label>
      </div>
      {manual && options && (
        <label className="grid gap-1 text-xs">
          Manual model ID
          <input
            className={field}
            value={options.model ?? ""}
            onChange={(e) => configure({ model: e.target.value, manual: true, effort: null })}
          />
        </label>
      )}
      {error && (
        <p role="alert" className="text-sm text-del-ink">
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

const field = "min-w-0 rounded border border-rule bg-surface px-2 py-1.5 text-sm text-ink";
type AgentActionRowProps = {
  action: ActionView;
  providers: ProviderView[];
  drafts: Drafts<AgentDraft>;
  busy: boolean;
};
