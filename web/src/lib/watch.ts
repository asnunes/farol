import type { Revision } from "@/wire/Revision";

/** A notice can reach the tab before the HTTP response for the same write.
 * Compare it with the confirmed cache only after that response has been applied. */
export async function duringWrite<T>(kind: WriteKind, job: () => Promise<T>) {
  const current = writes.get(kind);

  const state = current ?? {
    active: 0,
    changes: new Map<string, Revision>(),
    reload: false,
  };

  if (current) state.reload = true; // Concurrent snapshots may arrive out of order.
  writes.set(kind, state);
  state.active++;
  try {
    return await job();
  } finally {
    if (--state.active === 0) {
      writes.delete(kind);
      if (state.reload || state.changes.size) {
        dispatch(kind, state.reload ? [] : [...state.changes.values()]);
      }
    }
  }
}

export function onNudge(kind: Nudge, fn: (changes: Revision[]) => void) {
  const listener = (event: Event) =>
    fn((event as CustomEvent<Revision[]>).detail);

  events.addEventListener(kind, listener);

  return () => events.removeEventListener(kind, listener);
}

export function receiveNudge(kind: string, change?: Revision | null) {
  if (kind === "reconnected") {
    for (const write of writes.values()) write.reload = true;
  }
  const state = writes.get(kind);

  if (state) {
    if (change) state.changes.set(change.key, change);
    else state.reload = true;

    return;
  }
  dispatch(kind, change ? [change] : []);
}

export type Nudge =
  | "reconnected"
  | "mode"
  | "progress"
  | "map"
  | "head"
  | "comments"
  | "lenses"
  | "pull-request";

function dispatch(kind: string, changes: Revision[]) {
  events.dispatchEvent(new CustomEvent(kind, { detail: changes }));
}

type WriteKind = "comments" | "progress" | "mode";
type PendingWrites = {
  active: number;
  changes: Map<string, Revision>;
  reload: boolean;
};
const writes = new Map<string, PendingWrites>();
const events = new EventTarget();
