import type { AgentTarget } from "@/wire/AgentTarget";
import type { ProviderView } from "@/wire/ProviderView";
import { AgentSettingField } from "./AgentSettingField";

export function ProviderSelect({
  providers,
  selected,
  busy,
  onChange,
}: ProviderSelectProps) {
  function select(id: string) {
    onChange(
      id
        ? {
            kind: "independent",
            provider: id,
            options: { model: null, effort: null, manual: false },
          }
        : { kind: "origin" },
    );
  }

  return (
    <AgentSettingField label="Provider">
      <select
        disabled={busy}
        aria-label="Default destination"
        value={selected ?? ""}
        onChange={(event) => select(event.target.value)}
      >
        <option value="">Original session</option>
        {selected &&
          !providers.some((provider) => provider.id === selected) && (
            <option value={selected}>{selected} (missing)</option>
          )}
        {providers.map((p) => (
          <option key={p.id} value={p.id} disabled={!p.available}>
            {p.label}
            {!p.available && ` · ${p.status}`}
          </option>
        ))}
      </select>
    </AgentSettingField>
  );
}

export type ProviderChoice = ProviderView & { status: string };

type ProviderSelectProps = {
  providers: ProviderChoice[];
  selected?: string;
  busy: boolean;
  onChange: (target: AgentTarget) => void;
};
