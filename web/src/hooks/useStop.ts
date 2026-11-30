import { useMutation } from "@tanstack/react-query";
import { api } from "@/api";

/** Stopping the server from the page, and whether it has stopped: once it
 * has, nothing on the page will answer any more, so the page says so instead
 * of looking alive. */
export function useStop() {
  return useMutation({ mutationFn: () => api.closeReview() });
}

export type StopState = ReturnType<typeof useStop>;
