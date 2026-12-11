/** An omitted override delegates to the CLI. A list of supported efforts
 * alone cannot tell us which one the provider will use. */
export function modelSummary(
  model?: string | null,
  effort?: string | null,
): string {
  if (!model && !effort) return "Provider default";

  const level = effort
    ? effort.charAt(0).toUpperCase() + effort.slice(1)
    : "Default effort";

  return `${model ?? "Default model"} · ${level}`;
}
