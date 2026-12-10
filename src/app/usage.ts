import { useEffect } from "react";

import { useApp } from "@/app/context";
import { call } from "@/lib/ipc";

const report = () => void call("report_usage").catch(() => undefined);

/** Sends the usage report that is due, once, when the app starts. */
export function useUsageReport() {
  useEffect(report, []);
}

/** The usage data switch. Changing it counts as having seen what is sent. */
export function useUsageData() {
  const { settings, saveSettings } = useApp();
  const set = (sendUsageData: boolean) =>
    saveSettings({ sendUsageData, usageDataShown: true }).then(report);
  return [settings.sendUsageData, set] as const;
}
