import { queryKeys } from "@/lib/queryKeys";
import { api, type SettingValue } from "@/api";
import { useSettingsResource } from "./useSettingsResource";

export function useConfig(enabled: boolean) {
  const { data: config, error, saving, save } = useSettingsResource(queryKeys.config, api.config, enabled);
  return {
    config, error, saving,
    setSetting: (key: string, value: SettingValue) => save(() => api.setSetting(key, value)),
    resetSetting: (key: string) => save(() => api.resetSetting(key)),
  };
}
