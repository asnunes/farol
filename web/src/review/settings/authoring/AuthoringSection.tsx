import { useState } from "react";
import { ArrowLeft, Highlighter, Plus, ScanSearch } from "lucide-react";
import { Button } from "@/components/ui/button";
import { LensCatalog } from "./LensCatalog";
import { HighlightCatalog } from "./HighlightCatalog";
import { LensEditor } from "./LensEditor";
import { HighlightEditor } from "./HighlightEditor";
import { GeneratedSkill } from "./GeneratedSkill";
import type { Authoring } from "@/hooks/useAuthoring";

export function AuthoringSection({ authoring }: AuthoringSectionProps) {
  const [tab, setTab] = useState<"lenses" | "highlights">("lenses");
  const [id, setId] = useState<string | null>(null);
  const { configuration, saved, errors, notice, saving } = authoring;
  const selectedId = id ? (authoring.ids[id] ?? id) : null;
  const lens = configuration.lenses.find((l) => l.id === selectedId);
  const highlight = configuration.highlights.find((h) => h.id === selectedId);
  const editing = id !== null && (tab === "lenses" ? !!lens : !!highlight);

  function navigate(next: typeof tab, nextId: string | null = null) {
    setTab(next);
    setId(nextId);
  }

  if (authoring.loading)
    return (
      <p className="text-sm text-ink-muted">Loading authoring configuration…</p>
    );
  if (authoring.error)
    return (
      <p role="alert" className="text-sm text-del-ink">
        {authoring.error}
      </p>
    );

  return (
    <div className="authoring-section">
      <p className="mb-6 text-sm text-ink-muted">
        Shape what the agent explains and highlights in a review.
      </p>
      <div className="mb-6 flex flex-wrap items-start justify-between gap-3 border-b border-rule">
        <div
          role="tablist"
          aria-label="Review authoring"
          className="flex gap-5"
        >
          {TABS.map(({ value, title, Icon }) => (
            <button
              key={value}
              role="tab"
              aria-selected={tab === value}
              className={
                "-mb-px flex items-center gap-2 border-b-2 pb-3 text-sm " +
                (tab === value
                  ? "border-highlight text-ink"
                  : "border-transparent text-ink-muted")
              }
              onClick={() => navigate(value)}
            >
              <Icon className="size-3.5" />
              {title}
            </button>
          ))}
        </div>
        {!editing && (
          <Button
            variant="outline"
            size="xs"
            disabled={saving}
            onClick={() =>
              setId(authoring.add(tab === "lenses" ? "lens" : "highlight"))
            }
          >
            <Plus className="size-3.5" />
            {tab === "lenses" ? "Add lens" : "Add highlight"}
          </Button>
        )}
      </div>
      <fieldset disabled={saving} className="min-w-0 border-0 p-0">
        {editing && (
          <>
            <button
              className="mb-4 flex items-center gap-1.5 text-xs text-ink-muted hover:text-ink"
              onClick={() => setId(null)}
            >
              <ArrowLeft className="size-3.5" />
              Back to {tab}
            </button>
            <h3 className="mb-6 text-base font-semibold">
              {tab === "lenses"
                ? lens?.title || "New lens"
                : highlight?.title || "New highlight"}
            </h3>
          </>
        )}
        {!editing && tab === "lenses" && (
          <LensCatalog
            configuration={configuration}
            saved={saved?.lenses ?? []}
            onEdit={setId}
            onChange={authoring.lens}
          />
        )}
        {!editing && tab === "highlights" && (
          <HighlightCatalog
            configuration={configuration}
            saved={saved?.highlights ?? []}
            onEdit={setId}
          />
        )}
        {editing && tab === "lenses" && lens && (
          <LensEditor
            lens={lens}
            highlights={configuration.highlights}
            idLabel={lens.id}
            onChange={authoring.lens}
            onDelete={() => {
              authoring.remove("lens", lens.id);
              setId(null);
            }}
            onHighlight={(next) => navigate("highlights", next)}
          />
        )}
        {editing && tab === "highlights" && highlight && (
          <HighlightEditor
            highlight={highlight}
            lenses={configuration.lenses}
            idLabel={highlight.id}
            onChange={authoring.highlight}
            onDelete={() => {
              authoring.remove("highlight", highlight.id);
              setId(null);
            }}
            onLens={(next) => navigate("lenses", next)}
          />
        )}
      </fieldset>
      {Object.entries(errors).map(([key, error]) => (
        <p key={key} role="alert" className="mt-3 text-sm text-del-ink">
          {error}
        </p>
      ))}
      {saved?.problems.map((problem) => (
        <p key={problem} role="alert" className="mt-3 text-sm text-del-ink">
          {problem}
        </p>
      ))}
      {notice && (
        <p role="status" className="mt-3 text-sm text-ink-muted">
          {notice}
        </p>
      )}
      <GeneratedSkill drafts={authoring.drafts} dirty={authoring.count > 0} />
    </div>
  );
}

type AuthoringSectionProps = { authoring: Authoring };

const TABS = [
  { value: "lenses", title: "Lenses", Icon: ScanSearch },
  { value: "highlights", title: "Highlights", Icon: Highlighter },
] as const;
