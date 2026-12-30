import { create } from "zustand";

import { sourceName } from "@/lib/format";
import type { Mod, Source } from "@/lib/types";

export type StateFilter = "all" | "on" | "off" | "problems";
export type SortBy = "name" | "recent" | "size" | "on";

export interface Filters {
  search: string;
  state: StateFilter;
  sources: Source[];
  categories: string[];
  tags: string[];
}

export const NO_FILTERS: Filters = {
  search: "",
  state: "all",
  sources: [],
  categories: [],
  tags: [],
};

export const SORTS: readonly { value: SortBy; label: string }[] = [
  { value: "name", label: "Name" },
  { value: "recent", label: "Newest" },
  { value: "size", label: "Size" },
  { value: "on", label: "On first" },
];

const STATE_NAMES: Record<StateFilter, string> = {
  all: "",
  on: "On",
  off: "Off",
  problems: "Problems",
};

export const allTags = (mod: Mod) => [...mod.tags, ...mod.userTags];

export const extraFilters = (filters: Filters) =>
  filters.sources.length + filters.categories.length + filters.tags.length;

export const isFiltering = (filters: Filters) =>
  filters.search.trim() !== "" || filters.state !== "all" || extraFilters(filters) > 0;

/** "Search: “alien”, Off, Nexus" */
export function describeFilters(filters: Filters): string {
  const search = filters.search.trim();
  return [
    search && `Search: “${search}”`,
    STATE_NAMES[filters.state],
    ...filters.sources.map(sourceName),
    ...filters.categories,
    ...filters.tags,
  ]
    .filter(Boolean)
    .join(", ");
}

export function applyFilters(
  mods: Mod[],
  filters: Filters,
  withProblems: ReadonlySet<string>,
): Mod[] {
  const search = filters.search.trim().toLowerCase();
  return mods.filter((mod) => {
    if (
      search &&
      !mod.title.toLowerCase().includes(search) &&
      !mod.dlcName.toLowerCase().includes(search)
    ) {
      return false;
    }
    if (filters.state === "on" && !mod.enabled) return false;
    if (filters.state === "off" && mod.enabled) return false;
    if (filters.state === "problems" && !withProblems.has(mod.key) && mod.error === null)
      return false;
    if (filters.sources.length > 0 && !filters.sources.includes(mod.source)) return false;
    if (filters.categories.length > 0 && !filters.categories.includes(mod.category ?? ""))
      return false;
    return filters.tags.length === 0 || allTags(mod).some((tag) => filters.tags.includes(tag));
  });
}

const byName = (a: Mod, b: Mod) =>
  a.title.localeCompare(b.title, undefined, { sensitivity: "base" });

export function sortMods(mods: Mod[], by: SortBy): Mod[] {
  const compare: Record<SortBy, (a: Mod, b: Mod) => number> = {
    name: byName,
    recent: (a, b) => (b.installedAt ?? 0) - (a.installedAt ?? 0) || byName(a, b),
    size: (a, b) => b.size - a.size || byName(a, b),
    on: (a, b) => Number(b.enabled) - Number(a.enabled) || byName(a, b),
  };
  return [...mods].sort(compare[by]);
}

interface ModsView {
  filters: Filters;
  sort: SortBy;
  /** Keys of the mods ticked for a bulk change. */
  checked: ReadonlySet<string>;
  setFilters: (patch: Partial<Filters>) => void;
  clearFilters: () => void;
  setSort: (sort: SortBy) => void;
  setChecked: (checked: ReadonlySet<string>) => void;
}

/** How the Mods list is filtered and sorted, kept while the app is open. */
export const useModsView = create<ModsView>((set) => ({
  filters: NO_FILTERS,
  sort: "name",
  checked: new Set(),
  setFilters: (patch) => set((state) => ({ filters: { ...state.filters, ...patch } })),
  clearFilters: () => set({ filters: NO_FILTERS }),
  setSort: (sort) => set({ sort }),
  setChecked: (checked) => set({ checked }),
}));
