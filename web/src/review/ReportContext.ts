import { createContext } from "react";
import type { CitationView } from "@/api";
import type { ReferenceView } from "@/wire/ReferenceView";

export const ReportContext = createContext<ReportContextValue | null>(null);

type ReportContextValue = {
  references: ReferenceView[];
  expanded: (id: string) => boolean;
  toggle: (id: string) => void;
  onCite: (citation: CitationView) => void;
};
