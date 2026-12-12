import { loginLabel, useProviderLogins } from "@/hooks/useProviderLogins";
import { useOrigin } from "@/hooks/useRecipients";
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
  const logins = useProviderLogins(true);
  const origin = useOrigin();

  const providers =
    view?.providers.map((p) => ({
      ...p,
      installed: p.available,
      available: p.available && logins.data?.[p.id] === "signed-in",
      status: !p.available
        ? "Executable unavailable"
        : logins.isFetching
          ? "Checking sign-in…"
          : loginLabel(logins.data?.[p.id]),
    })) ?? [];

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
            {origin
              ? `Original session · ${origin.harness} linked. Activity is unknown until it responds.`
              : "No original session available. Run farol open in the agent session to link it."}
          </p>
          <div className="divide-y divide-rule border-y border-rule">
            {view.actions.map((action) => (
              <AgentActionRow
                key={action.id}
                action={action}
                providers={providers}
                drafts={drafts}
                busy={busy}
              />
            ))}
          </div>
        </section>
      )}
      {view && page === "providers" && (
        <section
          aria-label="Providers"
          className="divide-y divide-rule border-y border-rule"
        >
          <div className="flex items-center justify-between gap-2 py-3 text-sm">
            Independent sessions use each CLI’s own login.
            <Button
              size="sm"
              variant="outline"
              disabled={logins.isFetching}
              onClick={() => void logins.refetch()}
            >
              Check sign-in
            </Button>
          </div>
          {providers.map((provider) => (
            <article key={provider.id}>
              <header className="flex items-center gap-3 py-4 text-sm">
                <HarnessMark harness={provider.harness} />
                <span className="min-w-0 flex-1 break-words font-medium">
                  {provider.label}
                </span>
                <span className="text-xs text-ink-muted">
                  {provider.status}
                </span>
              </header>
              {logins.data?.[provider.id] === "signed-out" && (
                <p className="pb-3 pl-6 text-sm">
                  Run{" "}
                  <code>
                    {provider.harness === "Codex"
                      ? "codex login"
                      : "claude auth login"}
                  </code>{" "}
                  in the provider environment, then check sign-in again.
                </p>
              )}
              {provider.installed &&
                logins.data?.[provider.id] !== "signed-out" && (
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
                )}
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
