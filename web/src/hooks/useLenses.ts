import { queryKeys } from "@/lib/queryKeys";
import { api, type LensChange, type LensDraft } from "@/api";
import { useSettingsResource } from "./useSettingsResource";

export function useLenses(enabled: boolean) {
  const { data, error, saving, save, saveBatch } = useSettingsResource(queryKeys.lenses, api.lenses, enabled);
  return {
    lenses: data?.lenses ?? [], error, saving,
    saveDrafts: (changes: LensDraft[]) => saveBatch(() => api.saveLensDrafts(changes)),
    change: (id: string, change: LensChange) => save(() => api.saveLens(id, change)),
  };
}
