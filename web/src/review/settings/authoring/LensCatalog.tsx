import { LensCatalogRow } from "./LensCatalogRow";
import { ScopeIndicator } from "./ScopeIndicator";
import { type Configuration, type ConfiguredLens } from "@/hooks/useAuthoring";

export function LensCatalog({
  configuration,
  saved,
  onEdit,
  onChange,
}: LensCatalogProps) {
  if (!configuration.lenses.length)
    return (
      <p className="py-10 text-sm text-ink-muted">
        Add a lens to define what the agent should explain.
      </p>
    );

  return (
    <div className="lens-catalog flex flex-col gap-7">
      {(["pr", "block", "file"] as const).map((group) => {
        const lenses = configuration.lenses.filter(
          (lens) => lens.group === group,
        );

        if (!lenses.length) return null;

        return (
          <section key={group}>
            <div className="grid grid-cols-[minmax(0,1fr)_auto_auto] items-end gap-4 border-b border-rule pb-2 sm:grid-cols-[minmax(0,1fr)_140px_112px_52px]">
              <h3 className="font-mono text-[0.6875rem] tracking-wide text-ink-muted uppercase">
                <ScopeIndicator group={group} />
              </h3>
              <span className="hidden text-xs text-ink-muted sm:block">
                Highlights
              </span>
              <span className="text-xs text-ink-muted">Status</span>
              <span aria-hidden="true" />
            </div>
            <ul className="divide-y divide-rule">
              {lenses.map((lens) => (
                <LensCatalogRow
                  key={lens.id}
                  lens={lens}
                  highlights={configuration.highlights}
                  saved={saved.find((item) => item.id === lens.id)}
                  onEdit={onEdit}
                  onChange={onChange}
                />
              ))}
            </ul>
          </section>
        );
      })}
    </div>
  );
}

type LensCatalogProps = {
  configuration: Configuration;
  saved: ConfiguredLens[];
  onEdit: (id: string) => void;
  onChange: (lens: ConfiguredLens) => void;
};
