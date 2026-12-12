import { useContext } from "react";
import {
  OpenAgentSettings,
  useDefaultRecipient,
  useOrigin,
} from "@/hooks/useRecipients";
import { loginLabel } from "@/hooks/useProviderLogins";

export function AgentHint({ agent }: AgentHintProps) {
  const open = useContext(OpenAgentSettings);
  const selected = useDefaultRecipient();
  const origin = useOrigin();

  return (
    <p className="mt-1.5 font-sans text-xs text-ink-muted">
      {selected?.recipient.kind === "independent" && (
        <span>
          {selected.label} · Independent ·{" "}
          {selected.checking ? "Checking sign-in…" : loginLabel(selected.login)}
          .{" "}
        </span>
      )}
      {origin ? (
        <>Original session · {origin.harness} linked · Live status unknown.</>
      ) : (
        <>
          No original session available. Run <code>farol open</code> in the
          agent session to link it.
        </>
      )}
      {!agent && !selected?.checking && open && (
        <>
          {" "}
          <button
            type="button"
            className="text-comment-ink underline underline-offset-2"
            onClick={open}
          >
            Check providers
          </button>
        </>
      )}
    </p>
  );
}

type AgentHintProps = { agent: string | null };
