import { useId } from "react";
import { Check, ChevronDown, Monitor } from "lucide-react";
import { HarnessMark } from "@/components/HarnessMark";
import { cn } from "@/lib/utils";
import type { Drafts } from "@/hooks/useDrafts";
import type { AgentDraft } from "./AgentsSection";
import type { ActionView } from "@/wire/ActionView";
import type { AgentTarget } from "@/wire/AgentTarget";
import type { ModelOptions } from "@/wire/ModelOptions";
import type { ProviderView } from "@/wire/ProviderView";

export function AgentActionRow({ action, providers, drafts, busy, open, toggle }: AgentActionRowProps) {
  const panel = useId();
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
    <div>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={panel}
        onClick={toggle}
        className="flex w-full items-center justify-between gap-4 rounded-sm py-4 text-left hover:bg-sunken focus-visible:outline-highlight"
      >
        <span className="min-w-0">
          <span className="block font-sans text-base font-semibold text-ink">{action.label}</span>
          <span
            className={cn(
              "mt-1 flex flex-wrap items-center gap-x-2 text-sm text-ink-muted",
              error && "text-del-ink",
            )}
          >
            {independent ? (
              <HarnessMark harness={provider?.harness ?? independent.provider} />
            ) : (
              <Monitor className="size-3.5" aria-hidden="true" />
            )}
            {independent
              ? [
                  provider?.label ?? independent.provider,
                  model?.label ?? options?.model ?? "Provider default",
                  options?.effort,
                ]
                  .filter(Boolean)
                  .join(" · ")
              : "Original session"}
            {error && !open && <span>· Needs attention</span>}
          </span>
        </span>
        <ChevronDown
          className={cn("mr-1 size-4 shrink-0 text-ink-muted", open && "rotate-180")}
          aria-hidden="true"
        />
      </button>
      {open && (
        <fieldset
          id={panel}
          disabled={busy}
          aria-label={action.label}
          className="mb-5 space-y-4 rounded-md border border-rule bg-surface p-4 sm:p-5"
        >
          <fieldset className="space-y-2">
            <legend className="text-xs font-semibold text-ink-soft">Run in</legend>
            <div className="flex flex-wrap gap-2">
              {[{ id: "", label: "Original session", available: true, harness: null }, ...providers].map(
                (choice) => {
                  const selected = choice.id === (independent?.provider ?? "");
                  return (
                    <label
                      key={choice.id}
                      className={cn(
                        "relative inline-flex cursor-pointer items-center gap-2 rounded-md border px-3 py-2 text-sm has-focus-visible:outline-2 has-focus-visible:outline-highlight",
                        selected
                          ? "border-highlight bg-highlight-dim font-medium text-ink"
                          : "border-rule text-ink-soft hover:border-rule-strong",
                        !choice.available && "cursor-not-allowed opacity-60",
                      )}
                    >
                      <input
                        type="radio"
                        name={panel}
                        className="sr-only"
                        checked={selected}
                        disabled={!choice.available}
                        onChange={() =>
                          change(
                            choice.id
                              ? {
                                  kind: "independent",
                                  provider: choice.id,
                                  options: { model: null, effort: null, manual: false },
                                }
                              : { kind: "origin" },
                          )
                        }
                      />
                      {choice.harness ? (
                        <span aria-hidden="true">
                          <HarnessMark harness={choice.harness} />
                        </span>
                      ) : (
                        <Monitor className="size-3.5" aria-hidden="true" />
                      )}
                      {choice.label}
                      {!choice.available && " (unavailable)"}
                      {selected && <Check className="size-3.5 text-highlight" aria-hidden="true" />}
                    </label>
                  );
                },
              )}
            </div>
          </fieldset>
          {independent && (
            <div className="grid gap-3 border-t border-rule pt-4 sm:grid-cols-[2fr_1fr]">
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
          )}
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
      )}
    </div>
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
  open: boolean;
  toggle: () => void;
};
