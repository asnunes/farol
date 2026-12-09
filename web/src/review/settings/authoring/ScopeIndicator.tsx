import { FileCode2, GitPullRequest, Layers } from "lucide-react";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import type { LensGroup } from "@/hooks/useAuthoring";

export function ScopeIndicator({
  group,
  iconOnly = false,
}: ScopeIndicatorProps) {
  const { icon: Icon, title, description } = scopes[group];

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          type="button"
          aria-label={title}
          className="inline-flex items-center gap-2 rounded-sm text-ink-muted outline-offset-4 hover:text-ink focus-visible:outline-highlight"
        >
          <Icon className="size-3.5 shrink-0" aria-hidden="true" />
          {!iconOnly && <span>{title}</span>}
        </button>
      </TooltipTrigger>
      <TooltipContent
        side="top"
        sideOffset={8}
        className="max-w-64 normal-case font-sans text-xs tracking-normal"
      >
        {description}
      </TooltipContent>
    </Tooltip>
  );
}

const scopes = {
  pr: {
    icon: GitPullRequest,
    title: "Pull request",
    description:
      "One answer for the entire pull request, across all blocks and files.",
  },
  block: {
    icon: Layers,
    title: "Block",
    description:
      "One answer per block, connecting the files that implement a feature or behavior.",
  },
  file: {
    icon: FileCode2,
    title: "File",
    description: "One answer per file, addressing that file’s changes.",
  },
};

type ScopeIndicatorProps = { group: LensGroup; iconOnly?: boolean };
