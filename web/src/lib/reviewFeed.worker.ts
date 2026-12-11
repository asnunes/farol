import { openFeed, type FeedMessage } from "./openFeed";

self.addEventListener("connect", (event) => {
  const port = (event as MessageEvent).ports[0];

  clients.add(port);
  if (status) port.postMessage(status);
  closeFeed ??= openFeed((message) => {
    if (message.type !== "nudge") status = message;
    for (const client of clients) client.postMessage(message);
  });

  const disconnect = () => {
    clients.delete(port);
    port.close();
    if (clients.size) return;
    closeFeed?.();
    closeFeed = undefined;
    status = undefined;
  };

  port.onmessage = disconnect;
  port.addEventListener("close", disconnect);
});

const clients = new Set<MessagePort>();
let status: FeedMessage | undefined;
let closeFeed: (() => void) | undefined;
