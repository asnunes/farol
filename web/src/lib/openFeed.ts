export function openFeed(receive: (message: FeedMessage) => void) {
  const stream = new EventSource("/api/sessions/watch");

  for (const type of ["catalog", "nudge"] as const) {
    stream.addEventListener(type, (event: MessageEvent<string>) =>
      receive({ type, data: event.data }),
    );
  }
  stream.onerror = () => receive({ type: "error", data: "" });

  return () => stream.close();
}

export type FeedMessage = { type: "catalog" | "nudge" | "error"; data: string };
