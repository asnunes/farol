import type { ReactElement } from "react";

export function AgentSettingField({ label, children }: AgentSettingFieldProps) {
  return (
    <label className="grid grid-cols-[4.5rem_minmax(0,1fr)] items-center gap-2 text-sm text-ink-muted *:min-w-0 *:max-w-full *:rounded *:border *:border-rule *:bg-surface *:px-2 *:py-1.5 *:text-sm *:text-ink">
      {label}
      {children}
    </label>
  );
}

type AgentSettingFieldProps = {
  label: string;
  children: ReactElement;
};
