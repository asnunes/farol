import { queryKeys } from "@/lib/queryKeys";
import { api, type LensChange, type NewLens } from "@/api";
import { useSettingsResource } from "./useSettingsResource";

export function useLenses(enabled: boolean) {
  const { data, error, saving, save } = useSettingsResource(queryKeys.lenses, api.lenses, enabled);
  return {
    lenses: data?.lenses ?? [], error, saving,
    add: (lens: NewLens) => save(() => api.addLens(lens)),
    change: (id: string, change: LensChange) => save(() => api.saveLens(id, change)),
    remove: (id: string) => save(() => api.deleteLens(id)),
  };
}
