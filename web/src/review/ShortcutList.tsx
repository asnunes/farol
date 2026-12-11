import { Kbd, KbdGroup } from "@/components/ui/kbd";

/** One run of keys and what they do. */
export function ShortcutList({ of }: ShortcutListProps) {
  return (
    <dl className="grid grid-cols-[7.5rem_minmax(0,1fr)] gap-x-4 gap-y-2 text-sm">
      {of.map(([key, what]) => (
        <div key={key} className="contents">
          <dt className="text-ink">
            <KbdGroup>
              {key.split(" / ").map((one) => (
                <Kbd
                  key={one}
                  className="border-rule-strong bg-sunken text-ink-soft"
                >
                  {one}
                </Kbd>
              ))}
            </KbdGroup>
          </dt>
          <dd className="font-serif text-ink-soft">{what}</dd>
        </div>
      ))}
    </dl>
  );
}

type ShortcutListProps = { of: [string, string][] };
