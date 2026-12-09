import {
  useMutation,
  useQuery,
  useQueryClient,
  type QueryKey,
} from "@tanstack/react-query";
import type { BatchResult } from "@/api";
import { said } from "@/lib/utils";

/** Settings writes return the whole resource, including defaults resolved by the server. */
export function useSettingsResource<T>(
  queryKey: QueryKey,
  read: () => Promise<T>,
  enabled: boolean,
) {
  const client = useQueryClient();
  const query = useQuery({ queryKey, queryFn: read, staleTime: 0, enabled });

  const mutation = useMutation({
    mutationFn: (write: () => Promise<BatchResult<T>>) => write(),
    onSuccess: async ({ resource }) => {
      if (resource === null) return;
      await client.cancelQueries({ queryKey });
      client.setQueryData(queryKey, resource);
    },
  });

  async function save(write: () => Promise<T>) {
    try {
      await mutation.mutateAsync(async () => ({
        resource: await write(),
        errors: {},
      }));

      return null;
    } catch (e) {
      return said(e);
    }
  }

  async function saveBatch(write: () => Promise<BatchResult<T>>) {
    return (await mutation.mutateAsync(write)).errors;
  }

  return {
    data: query.data,
    error: (mutation.error ?? query.error)?.message,
    saving: mutation.isPending,
    save,
    saveBatch,
  };
}
