import { ReportReferences } from "./ReportReferences";
import type { ComponentProps } from "react";
import type { ExtraProps } from "react-markdown";

export function ReportParagraph({ node, children }: ReportParagraphProps) {
  return (
    <>
      <p>{children}</p>
      <ReportReferences node={node} />
    </>
  );
}

type ReportParagraphProps = ComponentProps<"p"> & ExtraProps;
