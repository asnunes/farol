import type { WaitingView } from "@/api";

/** What the agent owes, in the words the thread's badge and the activity box
 * both use, written once so the two never describe the same wait apart.
 *
 * One word or two: who is on it is the harness's mark beside it, and what it
 * owes is the icon, the send plane for an answer and the ✦ for a pending
 * comment. */
export function waitingLine(waiting: WaitingView): string {
  if (waiting.stage === "queued") {
    return `Queued${waiting.position ? `, ${ordinal(waiting.position)}` : ""}`;
  }
  if (waiting.stage === "sent") return "Asked";

  return waiting.purpose === "pending" ? "Drafting" : "Answering";
}

/** 1st, 2nd, 3rd, 4th; 11th to 13th are the exception English makes. */
export function ordinal(n: number): string {
  const teen = n % 100 >= 11 && n % 100 <= 13;

  const suffix = teen
    ? "th"
    : (({ 1: "st", 2: "nd", 3: "rd" } as Record<number, string>)[n % 10] ??
      "th");

  return `${n}${suffix}`;
}
