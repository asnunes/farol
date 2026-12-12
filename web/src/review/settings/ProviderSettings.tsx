import { RefreshCw } from "lucide-react";
import { HarnessMark } from "@/components/HarnessMark";
import { Button } from "@/components/ui/button";
import type { Drafts } from "@/hooks/useDrafts";
import type { AgentDraft } from "@/api";
import type { Login } from "@/wire/Login";
import type { ProviderView } from "@/wire/ProviderView";

export function ProviderSettings({
  provider,
  status,
  login,
  drafts,
  refresh,
  busy,
}: Props) {
  const key = "providers:" + provider.id;
  const draft = drafts.get(key);

  const executable =
    draft?.kind === "provider" ? draft.executable : provider.executable;

  const cli = provider.harness === "Codex" ? "codex" : "claude";
  const { models, diagnostic } = provider.catalog;

  return (
    <article
      id={key}
      tabIndex={-1}
      className="-mx-3 rounded px-3 scroll-mt-24 border-b border-rule py-4 text-sm outline-none focus:bg-highlight-dim"
    >
      <header className="mb-3 flex items-center gap-2">
        <HarnessMark harness={provider.harness} />
        <h4 className="flex-1 font-medium">{provider.label}</h4>
        <span className="text-xs text-ink-muted">{status}</span>
      </header>
      <label className="flex items-center gap-3 text-ink-muted">
        Executable
        <input
          className="min-w-0 flex-1 rounded border border-rule bg-surface px-2 py-1.5 font-mono text-xs text-ink"
          placeholder={cli}
          disabled={busy}
          value={executable ?? ""}
          onChange={(event) => {
            const value = event.target.value || null;

            if (value === provider.executable) drafts.unset(key);
            else drafts.set({ kind: "provider", key, executable: value });
          }}
        />
      </label>
      {drafts.error(key) && (
        <p role="alert" className="text-del-ink">
          {drafts.error(key)}
        </p>
      )}
      {login === "signed-out" && provider.available && (
        <p className="mt-3 text-ink-muted">
          Run{" "}
          <code>{cli === "codex" ? "codex login" : "claude auth login"}</code>{" "}
          in the provider environment, then check sign-in again.
        </p>
      )}
      {provider.available && (
        <div className="mt-2 flex flex-wrap items-start justify-between gap-2">
          <details className="min-w-0 flex-1 text-ink-muted">
            <summary className="cursor-pointer py-1">
              Models ({models.length})
            </summary>
            {diagnostic ?? (
              <ul>
                {models.map((m) => (
                  <li className="flex justify-between gap-2 py-1" key={m.id}>
                    {m.label}
                    <code className="break-all text-xs">{m.id}</code>
                  </li>
                ))}
              </ul>
            )}
          </details>
          <Button
            size="xs"
            variant="ghost"
            disabled={busy || !!draft}
            onClick={() => refresh(provider.id)}
          >
            <RefreshCw className="size-3.5" />
            Refresh models
          </Button>
        </div>
      )}
    </article>
  );
}
type Props = {
  login?: Login;
  provider: ProviderView;
  status: string;
  drafts: Drafts<AgentDraft>;
  refresh: (id: string) => void;
  busy: boolean;
};
