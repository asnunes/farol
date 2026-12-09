import { useState } from "react";
import Markdown, { defaultUrlTransform, type Components } from "react-markdown";
import type { CitationView, LensView } from "@/api";
import { ReportContext } from "./ReportContext";
import { ReportLink } from "./ReportLink";
import { ReportParagraph } from "./ReportParagraph";
import { ReportListItem } from "./ReportListItem";

/** Render the complete Markdown tree; excerpts follow the paragraph that cites them. */
export function ReportText({ lens, onCite }: ReportTextProps) {
  const [overrides, setOverrides] = useState<Record<string, boolean>>({});

  const expanded = (id: string) =>
    overrides[id] ??
    !lens.references.find((reference) => reference.id === id)?.initialCollapsed;

  const toggle = (id: string) =>
    setOverrides((previous) => ({ ...previous, [id]: !expanded(id) }));

  if (lens.state === "missing")
    return <p className="text-ink-muted">Not written yet.</p>;

  return (
    <ReportContext.Provider
      value={{ references: lens.references, expanded, toggle, onCite }}
    >
      <div className="report-text min-w-0 [&_p]:max-w-[76ch] [&_p+p]:mt-3 [&_li]:ml-4 [&_li]:list-disc [&_pre]:overflow-auto [&_pre]:bg-sunken [&_pre]:p-3 [&_code]:font-mono [&_code]:text-[0.85em] [&_a]:underline">
        <Markdown
          urlTransform={(url) =>
            url.startsWith("ref:") &&
            lens.references.some((reference) => "ref:" + reference.id === url)
              ? url
              : defaultUrlTransform(url)
          }
          components={COMPONENTS}
        >
          {lens.text}
        </Markdown>
      </div>
    </ReportContext.Provider>
  );
}

const COMPONENTS: Components = {
  a: ReportLink,
  p: ReportParagraph,
  li: ReportListItem,
};

type ReportTextProps = {
  lens: LensView;
  onCite: (citation: CitationView) => void;
};
