import type { QueryClient } from "@tanstack/react-query";

/** An SSE event or a completed write can arrive during the first GET.
 * Invalidation normally joins that initial request, whose snapshot may predate the change. */
export async function revalidate(client: QueryClient, resource: "review" | "comments" | "github") {
  const queryKey = [resource];
  await client.cancelQueries({
    queryKey,
    fetchStatus: "fetching",
    predicate: query => query.state.data === undefined,
  });
  return client.invalidateQueries({ queryKey });
}
