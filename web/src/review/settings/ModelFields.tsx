import type { Model } from "@/wire/Model";
import type { ModelOptions } from "@/wire/ModelOptions";
import { AgentSettingField } from "./AgentSettingField";

export function ModelFields({
  options,
  models,
  selected,
  busy,
  onChange,
}: ModelFieldsProps) {
  return (
    <>
      <AgentSettingField label="Model">
        <select
          disabled={busy}
          aria-label="Model"
          value={
            options.manual
              ? "manual"
              : options.model
                ? "model:" + options.model
                : ""
          }
          onChange={(e) =>
            onChange({
              model:
                e.target.value === "manual"
                  ? ""
                  : e.target.value.slice(6) || null,
              manual: e.target.value === "manual",
              effort: null,
            })
          }
        >
          <option value="">Provider default</option>
          {!options.manual && options.model && !selected && (
            <option value={"model:" + options.model}>
              {options.model} (unlisted)
            </option>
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
      </AgentSettingField>
      {options.manual && (
        <AgentSettingField label="Model ID">
          <input
            disabled={busy}
            aria-label="Manual model ID"
            value={options.model ?? ""}
            onChange={(e) =>
              onChange({ model: e.target.value, manual: true, effort: null })
            }
          />
        </AgentSettingField>
      )}
      <AgentSettingField label="Effort">
        <select
          aria-label="Effort"
          disabled={busy || (!selected?.efforts.length && !options.effort)}
          value={options.effort ?? ""}
          onChange={(e) =>
            onChange({ ...options, effort: e.target.value || null })
          }
        >
          <option value="">Provider default</option>
          {options.effort && !selected?.efforts.includes(options.effort) && (
            <option value={options.effort}>
              {options.effort} (unsupported)
            </option>
          )}
          {selected?.efforts.map((e) => (
            <option key={e} value={e}>
              {e.charAt(0).toUpperCase() + e.slice(1)}
            </option>
          ))}
        </select>
      </AgentSettingField>
    </>
  );
}

type ModelFieldsProps = {
  options: ModelOptions;
  models: Model[];
  selected?: Model;
  busy: boolean;
  onChange: (options: ModelOptions) => void;
};
