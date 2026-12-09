import { useContext, useState } from "react";
import Markdown, { defaultUrlTransform } from "react-markdown";
import type { Element, ElementContent } from "hast";
import type { CitationView, LensView } from "@/api";
import { Passage, PassageContext } from "./Passage";

/** Render the complete Markdown tree; excerpts follow the paragraph that cites them. */
export function ReportText({ lens, onCite }: ReportTextProps) {
  const context = useContext(PassageContext);
  const [overrides, setOverrides] = useState<Record<string, boolean>>({});

  const expanded = (id: string) =>
    overrides[id] ??
    !lens.references.find((r) => r.id === id)?.initialCollapsed;

  const toggle = (id: string) =>
    setOverrides((previous) => ({ ...previous, [id]: !expanded(id) }));

  const after = (node?: Element) =>
    referenceIds(node)
      .map((id) => lens.references.find((r) => r.id === id))
      .filter((r) => r && (r.display === "excerpt" || r.highlight))
      .map(
        (r) =>
          r && (
            <Passage
              key={r.id}
              reference={r}
              expanded={expanded(r.id)}
              onToggle={() => toggle(r.id)}
            />
          ),
      );

  if (lens.state === "missing")
    return <p className="text-ink-muted">Not written yet.</p>;

  return (
    <div className="report-text min-w-0 [&_p]:max-w-[76ch] [&_p+p]:mt-3 [&_li]:ml-4 [&_li]:list-disc [&_pre]:overflow-auto [&_pre]:bg-sunken [&_pre]:p-3 [&_code]:font-mono [&_code]:text-[0.85em] [&_a]:underline">
      <Markdown
        urlTransform={(url) =>
          url.startsWith("ref:") &&
          lens.references.some((r) => "ref:" + r.id === url)
            ? url
            : defaultUrlTransform(url)
        }
        components={{
          a: ({ href, children }) => {
            const reference = lens.references.find(
              (r) => "ref:" + r.id === href,
            );

            if (!reference) return <a href={href}>{children}</a>;

            const target = reference.target;

            const disclosure =
              reference.display === "excerpt" || !!reference.highlight;

            return (
              <button
                className={
                  "citation inline border-b border-dotted hover:text-ink " +
                  (reference.highlight
                    ? "border-highlight text-highlight"
                    : "border-rule-strong text-ink-muted")
                }
                title={target.path}
                aria-expanded={disclosure ? expanded(reference.id) : undefined}
                onClick={(event) => {
                  if (disclosure) {
                    toggle(reference.id);

                    return;
                  }

                  const citation =
                    target.kind === "lines"
                      ? { ...target, text: reference.id }
                      : {
                          text: reference.id,
                          path: target.path,
                          side: "new" as const,
                          from: 1,
                          to: 1,
                        };

                  if (context)
                    context.openFile(
                      target.path,
                      event.currentTarget,
                      citation,
                    );
                  else onCite(citation);
                }}
              >
                {children}
              </button>
            );
          },
          p: ({ node, children }) => (
            <>
              <p>{children}</p>
              {after(node)}
            </>
          ),
          li: ({ node, children }) => (
            <li>
              {children}
              {after(node)}
            </li>
          ),
        }}
      >
        {lens.text}
      </Markdown>
    </div>
  );
}

function referenceIds(node?: Element): string[] {
  const result: string[] = [];

  function visit(child: ElementContent) {
    if (
      child.type !== "element" ||
      child.tagName === "p" ||
      child.tagName === "li"
    )
      return;

    const href = child.properties?.href;

    if (
      child.tagName === "a" &&
      typeof href === "string" &&
      href.startsWith("ref:")
    )
      result.push(href.slice(4));

    child.children.forEach(visit);
  }

  node?.children.forEach(visit);

  return result;
}

type ReportTextProps = {
  lens: LensView;
  onCite: (citation: CitationView) => void;
};
