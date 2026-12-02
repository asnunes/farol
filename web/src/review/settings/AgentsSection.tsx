import { RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { AgentActionRow } from "./AgentActionRow";
import type { Drafts } from "@/hooks/useDrafts";
import type { AgentsView } from "@/wire/AgentsView";
import type { AgentTarget } from "@/wire/AgentTarget";

export function AgentsSection({ view, drafts, refresh, busy, error }: AgentsSectionProps) {
  return (
    <>
      {error && (
        <p role="alert" className="text-sm text-del-ink">
          {error}
        </p>
      )}
      {view ? (
        <>
          <section aria-label="Actions" className="space-y-3">
            <h3 className="font-semibold">Actions</h3>
            {view.actions.map((action) => (
              <AgentActionRow
                key={action.id}
                action={action}
                providers={view.providers}
                drafts={drafts}
                busy={busy}
              />
            ))}
          </section>
          <section aria-label="Available providers" className="space-y-2">
            <h3 className="font-semibold">Available providers</h3>
            {view.providers.map((provider) => (
              <details key={provider.id} className="rounded border border-rule bg-surface p-3">
                <summary className="cursor-pointer text-sm font-medium">
                  {provider.label}{" "}
                  <span className="ml-2 text-xs text-ink-muted">
                    {provider.available ? "Installed" : "Executable unavailable"}
                  </span>
                </summary>
                <div className="mt-3 space-y-2 text-sm">
                  <p>
                    {provider.catalog.diagnostic ??
                      (provider.catalog.models.length
                        ? provider.catalog.models.map((model) => model.label).join(", ")
                        : "No models reported.")}
                  </p>
                  <Button variant="outline" size="sm" disabled={busy} onClick={() => refresh(provider.id)}>
                    <RefreshCw className="size-3.5" />
                    Refresh models
                  </Button>
                </div>
              </details>
            ))}
          </section>
        </>
      ) : (
        !error && <p role="status">Loading agent settings…</p>
      )}
    </>
  );
}

export type AgentDraft = { key: string; target: AgentTarget };
type AgentsSectionProps = {
  view?: AgentsView;
  drafts: Drafts<AgentDraft>;
  refresh: (id: string) => void;
  busy: boolean;
  error?: string;
};
