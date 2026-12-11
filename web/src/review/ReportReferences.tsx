import { useContext } from "react";
import { Passage } from "./Passage";
import { ReportContext } from "./ReportContext";
import type { Element, ElementContent } from "hast";

export function ReportReferences({ node }: ReportReferencesProps) {
  const { references, expanded, toggle } = useContext(ReportContext)!;

  return referenceIds(node)
    .map((id) => references.find((reference) => reference.id === id))
    .filter(
      (reference) =>
        reference && (reference.display === "excerpt" || reference.highlight),
    )
    .map(
      (reference) =>
        reference && (
          <Passage
            key={reference.id}
            reference={reference}
            expanded={expanded(reference.id)}
            onToggle={() => toggle(reference.id)}
          />
        ),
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

type ReportReferencesProps = { node?: Element };
