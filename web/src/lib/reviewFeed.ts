import { openFeed, type FeedMessage } from "./openFeed";

/** All tabs on this host share one stream so they leave sockets free for writes. */
export function connectReviews(receive: (message: FeedMessage) => void) {
  if (typeof SharedWorker === "undefined") return openFeed(receive);

  const worker = new SharedWorker(
    new URL("./reviewFeed.worker.ts", import.meta.url),
    { type: "module" },
  );

  worker.port.onmessage = (event: MessageEvent<FeedMessage>) =>
    receive(event.data);

  const disconnect = () => {
    worker.port.postMessage("disconnect");
    worker.port.close();
  };

  const restore = (event: PageTransitionEvent) => {
    if (event.persisted) location.reload();
  };

  window.addEventListener("pagehide", disconnect);
  window.addEventListener("pageshow", restore);

  return () => {
    window.removeEventListener("pagehide", disconnect);
    window.removeEventListener("pageshow", restore);
    disconnect();
  };
}
