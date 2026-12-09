import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createContext, useState, type PropsWithChildren } from "react";

export function ReviewQueries({ children }: PropsWithChildren) {
  const [client] = useState(
    () =>
      new QueryClient({
        defaultOptions: {
          // Farol receives changes over SSE. A failed request is retried by the reader.
          queries: {
            staleTime: Infinity,
            retry: false,
            refetchOnWindowFocus: false,
            refetchOnReconnect: false,
            networkMode: "always",
          },
          // The review server is on localhost even while the browser is offline.
          mutations: { networkMode: "always" },
        },
      }),
  );

  return <QueryClientProvider client={client}>{children}</QueryClientProvider>;
}

export const ReadingGeneration = createContext(0);
