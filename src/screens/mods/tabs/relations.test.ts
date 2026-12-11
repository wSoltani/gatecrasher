import { describe, expect, it } from "vitest";

import type { Mod } from "@/lib/types";

import { relationsOf, unmetNeeds } from "./relations";

function mod(dlcName: string, patch: Partial<Mod> = {}): Mod {
  return {
    key: dlcName,
    dlcName,
    title: dlcName,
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

const HIGHLANDER = { workshopId: 1134256495, title: "X2WOTCCommunityHighlander v1.32.0" };

describe("what a Workshop page requires", () => {
  const colors = mod("Colors", {
    workshopId: 1,
    needs: [HIGHLANDER, { workshopId: 2, title: "[WotC] Mod Config Menu" }],
  });
  const highlander = mod("X2WOTCCommunityHighlander", { title: "Community Highlander" });
  const menu = mod("ModConfigMenu", { title: "Mod Config Menu", workshopId: 2, enabled: false });

  it("is listed under the installed copy's name, or the page's title", () => {
    const installed = relationsOf(colors, [colors, highlander, menu], "wotc").needs;
    expect(installed.map((need) => [need.name, need.mod?.key])).toEqual([
      ["Community Highlander", highlander.key],
      ["Mod Config Menu", menu.key],
    ]);

    const missing = relationsOf(colors, [colors], "wotc").needs;
    expect(missing.map((need) => [need.name, need.mod])).toEqual([
      ["Community Highlander", null],
      ["[WotC] Mod Config Menu", null],
    ]);
    expect(unmetNeeds(colors, [colors, highlander, menu], "wotc")).toBe(1);
  });

  it("shows on the required mod as needed by", () => {
    const mods = [colors, highlander, menu];
    expect(relationsOf(highlander, mods, "wotc").neededBy).toEqual([colors]);
    expect(relationsOf(menu, mods, "wotc").neededBy).toEqual([colors]);
  });
});
