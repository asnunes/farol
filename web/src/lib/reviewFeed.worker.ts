import { openFeed, type FeedMessage } from "./openFeed";

self.addEventListener("connect", (event) => {
  const port = (event as MessageEvent).ports[0];
  clients.add(port);
  if (catalog) port.postMessage(catalog);
  closeFeed ??= openFeed((message) => {
    if (message.type === "catalog") catalog = message;
    if (message.type === "error") catalog = undefined;
    for (const client of clients) client.postMessage(message);
  });
  const disconnect = () => {
    clients.delete(port);
    port.close();
    if (clients.size) return;
    closeFeed?.();
    closeFeed = undefined;
    catalog = undefined;
  };
  port.onmessage = disconnect;
  port.addEventListener("close", disconnect);
});

const clients = new Set<MessagePort>();
let catalog: FeedMessage | undefined;
let closeFeed: (() => void) | undefined;
