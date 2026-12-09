import { useContext, type ComponentProps } from "react";
import { PassageContext } from "./Passage";
import { ReportContext } from "./ReportContext";
import type { ExtraProps } from "react-markdown";

export function ReportLink({ href, children }: ReportLinkProps) {
  const context = useContext(PassageContext);
  const { references, expanded, toggle, onCite } = useContext(ReportContext)!;

  const reference = references.find((r) => "ref:" + r.id === href);

  if (!reference) return <a href={href}>{children}</a>;

  const target = reference.target;

  const disclosure = reference.display === "excerpt" || !!reference.highlight;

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
          context.openFile(target.path, event.currentTarget, citation);
        else onCite(citation);
      }}
    >
      {children}
    </button>
  );
}

type ReportLinkProps = ComponentProps<"a"> & ExtraProps;
