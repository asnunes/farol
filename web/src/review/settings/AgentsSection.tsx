import { useLayoutEffect } from "react";
import { useProviderLogins, loginLabel } from "@/hooks/useProviderLogins";
import { AgentDomainSection } from "./AgentDomainSection";
import { ProviderSettings } from "./ProviderSettings";
import { Button } from "@/components/ui/button";
import type { Drafts } from "@/hooks/useDrafts";
import type { AgentsView } from "@/wire/AgentsView";
import type { AgentDraft } from "@/api";

export function AgentsSection({
  anchor,
  navigate,
  view,
  drafts,
  refresh,
  busy,
  error,
}: AgentsSectionProps) {
  const logins = useProviderLogins(true);

  useLayoutEffect(() => {
    if (!anchor || !view) return;
    const target = document.getElementById(anchor);

    target?.scrollIntoView?.({ block: "start" });
    target?.focus({ preventScroll: true });
  }, [anchor, !!view]);
  if (!view)
    return error ? (
      <p role="alert">{error}</p>
    ) : (
      <p role="status">Loading agent settings…</p>
    );

  return (
    <>
      {error && (
        <p role="alert" className="text-sm text-del-ink">
          {error}
        </p>
      )}
      <section
        id="providers"
        tabIndex={-1}
        className="scroll-mt-6 outline-none"
        aria-label="Providers"
      >
        <header className="flex items-center justify-between gap-2 border-b border-rule pb-2">
          <h3 className="font-semibold">Providers</h3>
          <Button
            size="sm"
            variant="outline"
            disabled={logins.isFetching}
            onClick={() => void logins.refetch()}
          >
            Check sign-in
          </Button>
        </header>
        {view.providers.map((provider) => (
          <ProviderSettings
            key={provider.id}
            provider={provider}
            login={logins.data?.[provider.id]?.login}
            status={
              !provider.available
                ? "Executable unavailable"
                : logins.isFetching
                  ? "Checking sign-in…"
                  : loginLabel(logins.data?.[provider.id]?.login)
            }
            drafts={drafts}
            refresh={refresh}
            busy={busy}
          />
        ))}
      </section>
      {view.domains.map((domain) => (
        <AgentDomainSection
          key={domain.id}
          domain={domain}
          providers={view.providers}
          drafts={drafts}
          busy={busy}
          navigate={navigate}
          logins={logins.data}
        />
      ))}
    </>
  );
}

type AgentsSectionProps = {
  anchor?: string;
  navigate: (target: string) => void;
  view?: AgentsView;
  drafts: Drafts<AgentDraft>;
  refresh: (id: string) => void;
  busy: boolean;
  error?: string;
};
