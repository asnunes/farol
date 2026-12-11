import type { QueryClient, QueryKey } from "@tanstack/react-query";

/** An SSE event or a completed write can arrive during the first GET.
 * Invalidation normally joins that initial request, whose snapshot may predate the change. */
export async function revalidate(client: QueryClient, queryKey: QueryKey) {
  await client.cancelQueries({
    queryKey,
    fetchStatus: "fetching",
    predicate: (query) => query.state.data === undefined,
  });

  return client.invalidateQueries({ queryKey });
}
