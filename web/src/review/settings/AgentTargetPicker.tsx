import { Monitor } from "lucide-react";
import { Popover } from "radix-ui";
import { HarnessMark } from "@/components/HarnessMark";
import { modelSummary } from "@/lib/modelSummary";
import type { AgentTarget } from "@/wire/AgentTarget";
import type { ProviderChoice } from "./ProviderSelect";
import { ProviderSelect } from "./ProviderSelect";
import { ModelFields } from "./ModelFields";

export function AgentTargetPicker({
  actionLabel,
  target,
  providers,
  busy,
  onChange,
}: AgentTargetPickerProps) {
  const instance = target.kind === "independent" ? target : null;
  const provider = providers.find((p) => p.id === instance?.provider);
  const options = instance?.options;
  const models = provider?.catalog.models ?? [];

  const model = models.find((m) =>
    options?.model ? m.id === options.model : m.providerDefault,
  );

  const caption = instance
    ? modelSummary(
        options?.model ? (model?.label ?? options.model) : model?.resolvedLabel,
        options?.effort ?? model?.defaultEffort,
      )
    : null;

  const name = instance
    ? (provider?.label ?? instance.provider)
    : "Original session";

  return (
    <Popover.Root>
      <Popover.Trigger asChild>
        <button
          type="button"
          disabled={busy}
          aria-label={`Configure ${actionLabel}: ${name}${caption ? " · " + caption : ""}`}
          className="inline-flex max-w-full flex-wrap items-center gap-x-2 gap-y-1 rounded-md border border-rule bg-sunken px-3 py-1.5 text-sm text-ink transition-colors hover:border-rule-strong focus-visible:outline-highlight data-[state=open]:border-rule-strong"
        >
          <span aria-hidden="true">
            {instance ? (
              <HarnessMark harness={provider?.harness ?? name} />
            ) : (
              <Monitor className="size-4" />
            )}
          </span>
          <span className="font-medium">{name}</span>
          {provider && !provider.available && (
            <span className="text-ink-muted">{provider.status}</span>
          )}
          {caption && <span className="text-ink-soft">{caption}</span>}
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          aria-label={`Default configuration for ${actionLabel}`}
          align="start"
          sideOffset={5}
          collisionPadding={12}
          onEscapeKeyDown={(event) => event.stopPropagation()}
          className="z-50 grid w-80 max-w-[calc(100vw-1.5rem)] gap-3 rounded-lg border border-rule bg-surface p-4 text-sm text-ink shadow-md"
        >
          <ProviderSelect
            providers={providers}
            selected={instance?.provider}
            busy={busy}
            onChange={onChange}
          />
          {instance && (
            <ModelFields
              options={instance.options}
              models={models}
              selected={model}
              busy={busy}
              onChange={(options) => onChange({ ...instance, options })}
            />
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

type AgentTargetPickerProps = {
  actionLabel: string;
  target: AgentTarget;
  providers: ProviderChoice[];
  busy: boolean;
  onChange: (target: AgentTarget) => void;
};
