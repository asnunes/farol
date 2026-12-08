import type { ReactNode } from "react";
import { LensState } from "./lenses/LensState";
import { Prose } from "./Prose";
import { ReportText } from "./ReportText";
import { SeenBox } from "./lenses/SeenBox";
import { ProseThreads } from "./ProseThreads";
import type { BlockView, CitationView, LensView } from "@/api";
import type { CommentActions } from "@/hooks/useComments";

export function ReportBlock({ block, comments, onCite, onSeen, children }: ReportBlockProps) {
  return <section className="report-block border-t border-rule px-4 pt-7 pb-8 md:px-6" data-block={block.slug}>
    <h2 className="pl-7 font-sans text-lg font-semibold text-ink">{block.title}</h2>
    {block.context && <div className="mt-2 pl-7 text-sm text-ink-muted"><Prose>{block.context}</Prose></div>}
    <div className="pl-7"><ProseThreads about={{block: block.slug}} label={`Discuss ${block.title} with AI`} threads={comments.onBlock(block.slug)} actions={comments}/></div>
    {block.lenses.map(lens => <section className="report-lens mt-5" key={lens.key}
      data-lens={lens.id} data-lens-key={lens.key} data-place data-done={lens.seen ? "true" : undefined}>
      <div className="flex items-center gap-3">
        <SeenBox lens={lens} onSeen={onSeen}/>
        <h3 className="font-sans text-sm font-semibold text-ink">{lens.title}</h3><LensState lens={lens}/>
      </div>
      <div className="pl-7">
        <div className="mt-2 max-w-[76ch] font-serif text-[0.9375rem] leading-relaxed text-ink-soft">
          <ReportText lens={lens} onCite={onCite}/>
          {lens.canRemoveSeenMark && !lens.seen && <button className="mt-2 font-sans text-xs text-ink-muted underline" onClick={() => onSeen(lens, false)}>Clear previous seen mark</button>}
        </div>
        <ProseThreads about={lens.target ? {lens:lens.id,target:lens.target}:null}
          label={"Discuss "+lens.title+" with AI"} threads={comments.onLens(lens.key)} actions={comments}/>
      </div>
    </section>)}
    <div className="mt-4 pl-7">{children}</div>
  </section>;
}
type ReportBlockProps = {
  block: BlockView;
  comments: CommentActions;
  onCite: (citation: CitationView)=>void;
  onSeen: (lens: LensView, seen: boolean)=>void;
  children: ReactNode;
};
