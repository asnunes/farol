import { useState } from "react";
import { FileText } from "lucide-react";
import { Button } from "@/components/ui/button";
import { SkillDocument } from "./SkillDocument";
import type { CatalogDraft } from "@/wire/CatalogDraft";

export function GeneratedSkill({ drafts, dirty }: GeneratedSkillProps) {
  const [documentOpen, setDocumentOpen] = useState(false);

  return (
    <>
      <div className="generated-document mt-8 flex items-center gap-3 border-t border-rule pt-4">
        <FileText className="size-5 shrink-0 text-ink-muted" />
        <div className="min-w-0 flex-1">
          <button
            className="font-mono text-sm text-ink hover:text-highlight"
            onClick={() => setDocumentOpen(true)}
          >
            SKILL.md
          </button>
          <p className="mt-1 text-xs text-ink-muted">
            Generated from your lenses and highlights
          </p>
        </div>
        <span className="hidden text-xs text-ink-muted sm:block">
          {dirty ? "Unsaved changes" : "Saved configuration"}
        </span>
        <Button
          variant="outline"
          size="xs"
          onClick={() => setDocumentOpen(true)}
        >
          Open
        </Button>
      </div>
      <SkillDocument
        open={documentOpen}
        onOpenChange={setDocumentOpen}
        drafts={drafts}
        dirty={dirty}
      />
    </>
  );
}

type GeneratedSkillProps = {
  drafts: CatalogDraft[];
  dirty: boolean;
};
