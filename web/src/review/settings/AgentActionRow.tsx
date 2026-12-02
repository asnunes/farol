import { useId } from "react";
import { Monitor } from "lucide-react";
import { Popover } from "radix-ui";
import { HarnessMark } from "@/components/HarnessMark";
import { modelSummary } from "@/lib/modelSummary";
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

  const caption = instance
    ? modelSummary(
        options?.model ? (model?.label ?? options.model) : model?.resolvedLabel,
        options?.effort ?? model?.defaultEffort,
      )
    : null;
  const name = instance ? (provider?.label ?? instance.provider) : "Original session";
  return (
    <fieldset aria-labelledby={heading} disabled={busy} className="py-4">
      <h3 id={heading} className="mb-2 text-sm font-semibold text-ink">
        {action.label}
      </h3>
      <Popover.Root>
        <Popover.Trigger asChild>
          <button
            type="button"
            disabled={busy}
            aria-label={`Configure ${action.label}: ${name}${caption ? " · " + caption : ""}`}
            className="inline-flex max-w-full flex-wrap items-center gap-x-2 gap-y-1 rounded-md border border-rule bg-sunken px-3 py-1.5 text-sm text-ink transition-colors hover:border-rule-strong focus-visible:outline-highlight data-[state=open]:border-rule-strong"
          >
            <span aria-hidden="true">
              {instance ? <HarnessMark harness={provider?.harness ?? name} /> : <Monitor className="size-4" />}
            </span>
            <span className="font-medium">{name}</span>
            {caption && <span className="text-ink-soft">{caption}</span>}
          </button>
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content
            aria-label={`Default configuration for ${action.label}`}
            align="start"
            sideOffset={5}
            collisionPadding={12}
            onEscapeKeyDown={(event) => event.stopPropagation()}
            className="z-50 grid w-80 max-w-[calc(100vw-1.5rem)] gap-3 rounded-lg border border-rule bg-surface p-4 text-sm text-ink shadow-md"
          >
            <label className={row}>
              Provider
              <select
                className={field}
                disabled={busy}
                aria-label="Default destination"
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
            </label>
            {instance && options && (
              <>
                <label className={row}>
                  Model
                  <select
                    className={field}
                    disabled={busy}
                    aria-label="Model"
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
                  <label className={row}>
                    Model ID
                    <input
                      className={field}
                      disabled={busy}
                      aria-label="Manual model ID"
                      value={options.model ?? ""}
                      onChange={(e) => configure({ model: e.target.value, manual: true, effort: null })}
                    />
                  </label>
                )}
                <label className={row}>
                  Effort
                  <select
                    className={field}
                    aria-label="Effort"
                    disabled={busy || (!model?.efforts.length && !options.effort)}
                    value={options.effort ?? ""}
                    onChange={(e) => configure({ ...options, effort: e.target.value || null })}
                  >
                    <option value="">Provider default</option>
                    {options.effort && !model?.efforts.includes(options.effort) && (
                      <option value={options.effort}>{options.effort} (unsupported)</option>
                    )}
                    {model?.efforts.map((e) => (
                      <option key={e} value={e}>
                        {e.charAt(0).toUpperCase() + e.slice(1)}
                      </option>
                    ))}
                  </select>
                </label>
              </>
            )}
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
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
const row = "grid grid-cols-[4.5rem_minmax(0,1fr)] items-center gap-2 text-sm text-ink-muted";
const field = "min-w-0 max-w-full rounded border border-rule bg-surface px-2 py-1.5 text-sm text-ink";
type AgentActionRowProps = {
  action: ActionView;
  providers: ProviderView[];
  drafts: Drafts<AgentDraft>;
  busy: boolean;
};
