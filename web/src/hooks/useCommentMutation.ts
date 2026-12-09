import { said } from "@/lib/utils";
import {
  useMutation,
  useMutationState,
  useQueryClient,
} from "@tanstack/react-query";

/** Multiple editors can submit at once. Only the editor for the pending
 * subject should show its progress or ignore a repeated gesture. */
export function useCommentMutation<V, R>(
  operation: string,
  subject: (variables: V) => string,
  perform: (variables: V) => Promise<R>,
  onError: (message: string) => void,
) {
  const client = useQueryClient();
  const mutationKey = ["comment", operation];
  const { mutateAsync } = useMutation({ mutationKey, mutationFn: perform });

  const pending = useMutationState({
    filters: { mutationKey, exact: true, status: "pending" },
    select: (mutation) => mutation.state.variables as V,
  });

  async function run(variables: V) {
    const key = subject(variables);

    if (
      client.isMutating({
        mutationKey,
        exact: true,
        predicate: (mutation) => subject(mutation.state.variables as V) === key,
      })
    )
      return;
    try {
      return await mutateAsync(variables);
    } catch (error) {
      onError(said(error));

      return undefined;
    }
  }

  return {
    run,
    pendingFor: (key: string) =>
      pending.find((variables) => subject(variables) === key),
  };
}
