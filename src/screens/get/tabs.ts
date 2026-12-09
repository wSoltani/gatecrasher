export const GET_TABS = [
  { value: "workshop", label: "Workshop" },
  { value: "nexus", label: "Nexus" },
  { value: "core", label: "Core mods" },
  { value: "file", label: "From file" },
] as const;

export type GetTab = (typeof GET_TABS)[number]["value"];
