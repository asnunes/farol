import { ReportReferences } from "./ReportReferences";
import type { ComponentProps } from "react";
import type { ExtraProps } from "react-markdown";

export function ReportListItem({ node, children }: ReportListItemProps) {
  return (
    <li>
      {children}
      <ReportReferences node={node} />
    </li>
  );
}

type ReportListItemProps = ComponentProps<"li"> & ExtraProps;
