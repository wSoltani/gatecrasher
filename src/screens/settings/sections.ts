export const SETTINGS_SECTIONS = [
  { id: "games", label: "Games and folders" },
  { id: "config", label: "Config writing" },
  { id: "workshop", label: "Workshop" },
  { id: "storage", label: "Storage" },
  { id: "backups", label: "Backups" },
  { id: "appearance", label: "Appearance" },
  { id: "updates", label: "Updates" },
  { id: "usage", label: "Usage data" },
  { id: "logs", label: "Logs and support" },
  { id: "about", label: "About" },
] as const;

export type SettingsSection = (typeof SETTINGS_SECTIONS)[number]["id"];
