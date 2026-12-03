/** Broadcasts carry only event kinds. The page accepts them for its bound review. */
export function onNudge(kind: Nudge, fn: () => void) {
  events.addEventListener(kind, fn);
  return () => events.removeEventListener(kind, fn);
}

export function receiveNudge(kind: string) {
  events.dispatchEvent(new Event(kind));
}

export type Nudge = "reconnected" | "progress" | "map" | "head" | "comments" | "lenses" | "pull-request";

const events = new EventTarget();
