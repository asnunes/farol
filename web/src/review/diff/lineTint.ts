import type { DiffLine } from "@/api";

/** What a line is washed in, which both layouts ask for the same way. */
export function lineTint(line: DiffLine): string {
  return line.kind === "added"
    ? "add bg-add-bg text-add-ink"
    : line.kind === "removed"
      ? "del bg-del-bg text-del-ink"
      : "";
}
