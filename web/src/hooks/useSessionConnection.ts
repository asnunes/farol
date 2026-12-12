import { useEffect, useState } from "react";
import type { Destination } from "./useRecipients";

export function useSessionConnection({ domain, options, choose }: Destination) {
  const [connecting, setConnecting] = useState(false);
  const origin = options.find((o) => o.recipient.kind === "origin");

  // A session linked from another editor must not replace this editor's choice.
  useEffect(() => {
    if (!connecting || !origin) return;
    choose(origin);
    setConnecting(false);
  }, [connecting, origin, choose]);

  return {
    connecting,
    connect:
      domain === "ask" && !origin ? () => setConnecting(true) : undefined,
    close: () => setConnecting(false),
  };
}
