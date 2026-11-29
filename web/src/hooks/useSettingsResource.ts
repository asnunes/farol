import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { said } from "@/lib/utils";

/** Settings writes return the whole resource, including defaults resolved by the server. */
export function useSettingsResource<T>(key: string, read: () => Promise<T>, enabled: boolean) {
  const client = useQueryClient();
  const queryKey = [key];
  const query = useQuery({ queryKey, queryFn: read, staleTime: 0, enabled });
  const mutation = useMutation({
    mutationFn: (write: () => Promise<T>) => write(),
    onSuccess: async value => {
      await client.cancelQueries({ queryKey });
      client.setQueryData(queryKey, value);
    },
  });

  async function save(write: () => Promise<T>) {
    try {
      await mutation.mutateAsync(write);
      return null;
    } catch (e) {
      return said(e);
    }
  }

  return { data: query.data, error: (mutation.error ?? query.error)?.message, saving: mutation.isPending, save };
}
