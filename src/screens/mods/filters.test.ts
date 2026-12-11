import type { Mod } from "@/lib/types";

import {
  applyFilters,
  describeFilters,
  type Filters,
  isFiltering,
  NO_FILTERS,
  sortMods,
} from "./filters";

function mod(title: string, patch: Partial<Mod> = {}): Mod {
  const dlcName = title.replace(/\W/g, "");
  return {
    key: dlcName,
    dlcName,
    title,
    description: "",
    category: null,
    tags: [],
    userTags: [],
    userDescription: null,
    folder: `C:\\Mods\\${dlcName}`,
    source: "workshop",
    workshopId: null,
    version: null,
    requiresXpack: true,
    image: null,
    size: 1,
    installedAt: null,
    enabled: true,
    broken: false,
    hasArchive: false,
    usesHighlander: false,
    configFiles: [],
    declarations: [],
    needs: null,
    misplacedTextures: 0,
    readPackages: 0,
    unreadPackages: [],
    overrides: [],
    error: null,
    ...patch,
  };
}

const MODS = [
  mod("Evac All", { size: 30, installedAt: 300 }),
  mod("alien Pack", {
    enabled: false,
    source: "nexus",
    category: "Gameplay",
    size: 90,
    installedAt: 100,
  }),
  mod("Gotcha Again", { userTags: ["ui"], size: 60, installedAt: 200 }),
  mod("Broken Folder", { enabled: false, error: "unreadable" }),
];

const titles = (mods: Mod[]) => mods.map((each) => each.title);
const filtered = (patch: Partial<Filters>, problems: string[] = []) =>
  titles(applyFilters(MODS, { ...NO_FILTERS, ...patch }, new Set(problems)));

describe("applyFilters", () => {
  it("keeps everything when nothing is set", () => {
    expect(filtered({})).toHaveLength(MODS.length);
    expect(isFiltering(NO_FILTERS)).toBe(false);
  });

  it("searches titles and folder names without caring about case", () => {
    expect(filtered({ search: "  ALIEN " })).toEqual(["alien Pack"]);
    expect(filtered({ search: "gotchaagain" })).toEqual(["Gotcha Again"]);
  });

  it("filters by state", () => {
    expect(filtered({ state: "on" })).toEqual(["Evac All", "Gotcha Again"]);
    expect(filtered({ state: "off" })).toEqual(["alien Pack", "Broken Folder"]);
  });

  it("counts unreadable mods as problems", () => {
    expect(filtered({ state: "problems" }, ["EvacAll"])).toEqual(["Evac All", "Broken Folder"]);
  });

  it("combines source, category and tag", () => {
    expect(filtered({ sources: ["nexus"] })).toEqual(["alien Pack"]);
    expect(filtered({ categories: ["Gameplay"], state: "on" })).toEqual([]);
    expect(filtered({ tags: ["ui"] })).toEqual(["Gotcha Again"]);
  });
});

describe("sortMods", () => {
  it("sorts names without caring about case", () => {
    expect(titles(sortMods(MODS, "name"))[0]).toBe("alien Pack");
  });

  it("puts the newest, largest or enabled first", () => {
    expect(titles(sortMods(MODS, "recent")).slice(0, 3)).toEqual([
      "Evac All",
      "Gotcha Again",
      "alien Pack",
    ]);
    expect(titles(sortMods(MODS, "size"))[0]).toBe("alien Pack");
    expect(titles(sortMods(MODS, "on")).slice(0, 2)).toEqual(["Evac All", "Gotcha Again"]);
  });

  it("leaves the list it was given alone", () => {
    const before = titles(MODS);
    sortMods(MODS, "size");
    expect(titles(MODS)).toEqual(before);
  });
});

describe("describeFilters", () => {
  it("lists what is set, search first", () => {
    expect(
      describeFilters({ ...NO_FILTERS, search: " alien ", state: "off", sources: ["nexus"] }),
    ).toBe("Search: “alien”, Off, Nexus");
  });
});
