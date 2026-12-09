import { RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { HarnessMark } from "@/components/HarnessMark";
import { AgentActionRow } from "./AgentActionRow";
import type { Drafts } from "@/hooks/useDrafts";
import type { AgentsView } from "@/wire/AgentsView";
import type { AgentDraft } from "@/api";

export function AgentsSection({
  page,
  view,
  drafts,
  refresh,
  busy,
  error,
}: AgentsSectionProps) {
  return (
    <>
      {error && (
        <p role="alert" className="text-sm text-del-ink">
          {error}
        </p>
      )}
      {view && page === "actions" && (
        <section aria-label="Actions">
          <p className="mb-3 text-sm text-ink-muted">
            Default destination for each action. Choose another when you send.
          </p>
          <div className="divide-y divide-rule border-y border-rule">
            {view.actions.map((action) => (
              <AgentActionRow
                key={action.id}
                action={action}
                providers={view.providers}
                drafts={drafts}
                busy={busy}
              />
            ))}
          </div>
        </section>
      )}
      {view && page === "providers" && (
        <section
          aria-label="Available providers"
          className="divide-y divide-rule border-y border-rule"
        >
          {view.providers.map((provider) => (
            <article key={provider.id}>
              <header className="flex items-center gap-3 py-4 text-sm">
                <HarnessMark harness={provider.harness} />
                <span className="min-w-0 flex-1 break-words font-medium">
                  {provider.label}
                </span>
                <span className="text-xs text-ink-muted">
                  {provider.available ? "Installed" : "Executable unavailable"}
                </span>
              </header>
              <div className="pb-5 pl-6 text-sm">
                <div className="mb-2 flex items-center justify-between gap-2">
                  <h3 className="font-medium">Models</h3>
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={busy}
                    onClick={() => refresh(provider.id)}
                  >
                    <RefreshCw className="size-3.5" />
                    Refresh models
                  </Button>
                </div>
                {provider.catalog.diagnostic ? (
                  <p className="text-ink-muted">
                    {provider.catalog.diagnostic}
                  </p>
                ) : provider.catalog.models.length ? (
                  <ul className="divide-y divide-rule">
                    {provider.catalog.models.map((m) => (
                      <li
                        key={m.id}
                        className="flex flex-wrap justify-between gap-x-3 py-2"
                      >
                        <span>{m.label}</span>
                        <code className="break-all text-xs text-ink-muted">
                          {m.id}
                        </code>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p className="text-ink-muted">No models reported.</p>
                )}
              </div>
            </article>
          ))}
        </section>
      )}
      {!view && !error && <p role="status">Loading agent settings…</p>}
    </>
  );
}

type AgentsSectionProps = {
  page: "actions" | "providers";
  view?: AgentsView;
  drafts: Drafts<AgentDraft>;
  refresh: (id: string) => void;
  busy: boolean;
  error?: string;
};
