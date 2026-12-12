import { ArrowUpRight, CircleAlert, Star } from "lucide-react";
import { HarnessMark } from "@/components/HarnessMark";
import { Button } from "@/components/ui/button";
import { agentSections } from "@/lib/agentSections";
import { loginLabel } from "@/hooks/useProviderLogins";
import { ModelFields } from "./ModelFields";
import type { DomainView } from "@/wire/DomainView";
import type { DomainSettings } from "@/wire/DomainSettings";
import type { ProviderLoginView } from "@/wire/ProviderLoginView";
import type { ProviderView } from "@/wire/ProviderView";
import type { Drafts } from "@/hooks/useDrafts";
import type { AgentDraft } from "@/api";

export function AgentDomainSection({
  domain,
  providers,
  drafts,
  logins,
  busy,
  navigate,
}: Props) {
  const key = domain.id;
  const draft = drafts.get(key);
  const settings = draft?.kind === "domain" ? draft.settings : domain.settings;
  const title = agentSections[key];

  function update(next: DomainSettings) {
    if (JSON.stringify(next) === JSON.stringify(domain.settings))
      drafts.unset(key);
    else drafts.set({ key, kind: "domain", settings: next });
  }

  return (
    <section
      aria-label={title}
      tabIndex={-1}
      id={key}
      className="scroll-mt-6 outline-none"
    >
      <h3 className="border-b border-rule pb-2 font-semibold">{title}</h3>
      {key === "ask" && (
        <p className="mt-2 text-sm text-ink-muted">
          New conversations use the original session first, then your preferred
          provider.
        </p>
      )}
      {drafts.error(key) && (
        <p role="alert" className="text-sm text-del-ink">
          {drafts.error(key)}
        </p>
      )}
      {providers.map((p) => {
        const ready = logins?.[p.id]?.selectable;
        const preferred = settings.preferred === p.id;

        const options = settings.providers[p.id] ?? {
          model: null,
          effort: null,
          manual: false,
        };

        const models = p.catalog.models;

        const selected = models.find((m) =>
          options.model ? m.id === options.model : m.providerDefault,
        );

        const reason = p.available
          ? loginLabel(logins?.[p.id]?.login)
          : "Executable unavailable";

        return (
          <article
            key={p.id}
            id={key + ":" + p.id}
            tabIndex={-1}
            className="-mx-3 rounded px-3 scroll-mt-24 border-b border-rule py-4 outline-none focus:bg-highlight-dim"
          >
            <header className="mb-3 flex items-center gap-2">
              <button
                className="flex items-center gap-2 text-sm font-medium hover:underline"
                type="button"
                onClick={() => navigate("providers:" + p.id)}
                title={`Configure ${p.label}`}
              >
                <HarnessMark harness={p.harness} />
                {p.label}
                <ArrowUpRight className="size-3.5 text-ink-muted" />
              </button>
              {!ready && (
                <span
                  className="inline-flex items-center gap-1 text-xs text-ink-muted"
                  title={reason}
                >
                  <CircleAlert className="size-3.5" />
                  Unavailable
                </span>
              )}
              <Button
                className="ml-auto"
                size="xs"
                variant="ghost"
                disabled={!ready || busy}
                aria-pressed={preferred}
                aria-label={`Prefer ${p.label} for ${title}`}
                onClick={() =>
                  update({ ...settings, preferred: preferred ? null : p.id })
                }
              >
                <Star
                  className={
                    preferred ? "fill-current text-highlight" : "text-ink-muted"
                  }
                />
                {preferred && "Default"}
              </Button>
            </header>
            <fieldset
              aria-label={`${title} · ${p.label}`}
              disabled={!ready || busy}
              className="grid min-w-0 gap-3 disabled:opacity-50 lg:grid-cols-2"
            >
              <ModelFields
                busy={!ready || busy}
                models={models}
                selected={selected}
                options={options}
                onChange={(value) =>
                  update({
                    ...settings,
                    providers: { ...settings.providers, [p.id]: value },
                  })
                }
              />
            </fieldset>
          </article>
        );
      })}
    </section>
  );
}
type Props = {
  domain: DomainView;
  providers: ProviderView[];
  drafts: Drafts<AgentDraft>;
  logins?: Record<string, ProviderLoginView>;
  busy: boolean;
  navigate: (anchor: string) => void;
};
