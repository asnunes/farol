import { Eye } from "lucide-react";
import { Progress } from "@/components/ui/progress";

export function SeenProgress({ seen, total }: SeenProgressProps) {
  return (
    <span
      className="seen-progress inline-flex shrink-0 items-center gap-2 font-mono text-xs leading-4 tabular-nums text-ink-muted"
      title={`${seen} of ${total} files seen`}
    >
      <Eye className="size-3.5" aria-hidden="true" />
      <span aria-hidden="true">
        {seen}/{total}
      </span>
      <Progress
        className="h-1.5 w-14 bg-sunken"
        value={total ? (seen / total) * 100 : 0}
        aria-label={`${seen} of ${total} files seen`}
      />
    </span>
  );
}

type SeenProgressProps = { seen: number; total: number };
