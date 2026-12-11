import type { ReactNode } from "react";
import { ReportLens } from "./ReportLens";
import { Prose } from "./Prose";
import { ProseThreads } from "./ProseThreads";
import type { BlockView, CitationView, LensView } from "@/api";
import type { CommentActions } from "@/hooks/useComments";

export function ReportBlock({
  block,
  comments,
  onCite,
  onSeen,
  children,
}: ReportBlockProps) {
  return (
    <section
      className="report-block border-t border-rule px-4 pt-7 pb-8 md:px-6"
      data-block={block.slug}
    >
      <h2 className="pl-7 font-sans text-lg font-semibold text-ink">
        {block.title}
      </h2>
      {block.context && (
        <div className="mt-2 pl-7 text-sm text-ink-muted">
          <Prose>{block.context}</Prose>
        </div>
      )}
      <div className="pl-7">
        <ProseThreads
          about={{ block: block.slug }}
          label={`Discuss ${block.title} with AI`}
          threads={comments.onBlock(block.slug)}
          actions={comments}
        />
      </div>
      {block.lenses.map((lens) => (
        <ReportLens
          key={lens.key}
          lens={lens}
          comments={comments}
          onCite={onCite}
          onSeen={onSeen}
        />
      ))}
      <div className="mt-4 pl-7">{children}</div>
    </section>
  );
}

type ReportBlockProps = {
  block: BlockView;
  comments: CommentActions;
  onCite: (citation: CitationView) => void;
  onSeen: (lens: LensView, seen: boolean) => void;
  children: ReactNode;
};
