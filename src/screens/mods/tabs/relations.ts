import { nameOf } from "@/lib/copy";
import { CORE_DLC_NAMES, HIGHLANDER_WORKSHOP_IDS } from "@/lib/links";
import type { Declaration, Edition, Mod, Needed } from "@/lib/types";

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

export const highlanderOf = (edition: Edition) =>
  edition === "wotc" ? "X2WOTCCommunityHighlander" : "X2CommunityHighlander";

/** What a mod says about itself: the declarations filed under its own name, or all of them when none is. */
export function ownDeclarations(mod: Mod): Declaration[] {
  const own = mod.declarations.filter((declaration) => same(declaration.subject, mod.dlcName));
  return own.length > 0 ? own : mod.declarations;
}

export interface Related {
  dlcName: string;
  name: string;
  /** The installed copy, preferring one that is on. */
  mod: Mod | null;
}

const preferred = (copies: Mod[]) => copies.find((mod) => mod.enabled) ?? copies[0] ?? null;

function related(dlcName: string, mods: Mod[]): Related {
  return {
    dlcName,
    name: nameOf(dlcName, mods),
    mod: preferred(mods.filter((mod) => same(mod.dlcName, dlcName))),
  };
}

/** An item a Workshop page requires, under its page title until a copy is installed. */
function listed(need: Needed, mods: Mod[]): Related {
  const mod = preferred(mods.filter((other) => other.workshopId === need.workshopId));
  return {
    dlcName: mod?.dlcName ?? `workshop:${need.workshopId}`,
    name: mod?.title ?? need.title,
    mod,
  };
}

const lists = (mod: Mod, workshopId: number | null | undefined) =>
  workshopId != null && (mod.needs ?? []).some((need) => need.workshopId === workshopId);

function unique(names: string[]): string[] {
  const seen = new Set<string>();
  return names.filter((name) => {
    const key = name.toLowerCase();
    return !seen.has(key) && Boolean(seen.add(key));
  });
}

export interface Relations {
  needs: Related[];
  incompatible: Related[];
  neededBy: Mod[];
  runAfter: string[];
  runBefore: string[];
  runGroup: Declaration["runGroup"];
}

export function relationsOf(mod: Mod, mods: Mod[], edition: Edition): Relations {
  const own = ownDeclarations(mod);
  const highlander = highlanderOf(edition);
  const isCore = CORE_DLC_NAMES.includes(mod.dlcName.toLowerCase());
  const highlanderItem = HIGHLANDER_WORKSHOP_IDS[edition];
  const named = unique([
    ...((mod.usesHighlander || lists(mod, highlanderItem)) && !isCore ? [highlander] : []),
    ...own.flatMap((declaration) => declaration.required),
  ])
    .filter((name) => !same(name, mod.dlcName))
    .map((name) => related(name, mods));
  const fromPage = (mod.needs ?? [])
    .filter((need) => need.workshopId !== highlanderItem && need.workshopId !== mod.workshopId)
    .map((need) => listed(need, mods));
  // A required name with no installed copy can't be looked up; the page's own list says it better.
  const pageNamesMissing = fromPage.some((need) => !need.mod);
  const needs = [
    ...named.filter((need) => need.mod || same(need.dlcName, highlander) || !pageNamesMissing),
    ...fromPage.filter((need) => !named.some((known) => same(known.dlcName, need.dlcName))),
  ];

  const neededBy = mods.filter(
    (other) =>
      other.key !== mod.key &&
      ((same(mod.dlcName, highlander) &&
        (other.usesHighlander || lists(other, highlanderItem)) &&
        !CORE_DLC_NAMES.includes(other.dlcName.toLowerCase())) ||
        lists(other, mod.workshopId) ||
        ownDeclarations(other).some((declaration) =>
          declaration.required.some((name) => same(name, mod.dlcName)),
        )),
  );

  return {
    needs,
    incompatible: unique(own.flatMap((declaration) => declaration.incompatible)).map((name) =>
      related(name, mods),
    ),
    neededBy,
    runAfter: unique(own.flatMap((declaration) => declaration.runAfter)),
    runBefore: unique(own.flatMap((declaration) => declaration.runBefore)),
    runGroup:
      own.find((declaration) => declaration.runGroup !== "standard")?.runGroup ?? "standard",
  };
}

export interface Clash {
  baseClass: string;
  /** Other mods that replace the same class, those that are on first. */
  others: Mod[];
}

export function clashesOf(mod: Mod, mods: Mod[]): Clash[] {
  return mod.overrides.map((override) => ({
    baseClass: override.baseClass,
    others: mods
      .filter(
        (other) =>
          other.key !== mod.key &&
          other.overrides.some((theirs) => same(theirs.baseClass, override.baseClass)),
      )
      .toSorted((a, b) => Number(b.enabled) - Number(a.enabled)),
  }));
}

/** Classes this mod and another mod that is on both replace, while this mod is on too. */
export function activeClashes(mod: Mod, mods: Mod[]): number {
  if (!mod.enabled) return 0;
  return clashesOf(mod, mods).filter((clash) => clash.others.some((other) => other.enabled)).length;
}

/** Required mods that are off or missing, while this mod is on. */
export function unmetNeeds(mod: Mod, mods: Mod[], edition: Edition): number {
  if (!mod.enabled) return 0;
  return relationsOf(mod, mods, edition).needs.filter((need) => !need.mod?.enabled).length;
}
