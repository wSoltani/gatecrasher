import { call } from "./ipc";
import type { Edition } from "./types";

export const REPO_URL = "https://github.com/wSoltani/gatecrasher";
export const ISSUES_URL = `${REPO_URL}/issues/new`;
export const LICENCE_URL = `${REPO_URL}/blob/main/LICENSE`;
export const PRIVACY_URL = "https://gatecrasher.wsoltani.com/terms";
export const NEXUS_URL = "https://www.nexusmods.com/xcom2";

export const nexusSearchUrl = (name: string) =>
  `${NEXUS_URL}/search/?gsearch=${encodeURIComponent(name)}`;

export const skymodsSearchUrl = (workshopId: number) =>
  `https://catalogue.smods.ru/?s=${workshopId}&app=268500`;

export function openUrl(url: string): Promise<null> {
  return call("open_url", { url });
}

/** Opens a Workshop page, in the Steam client when `inSteam`, else in the browser. */
export function openWorkshopItem(link: string, inSteam: boolean): Promise<null> {
  return call("open_workshop", { link, search: null, inSteam });
}

export function openWorkshopPage(workshopId: number, inSteam: boolean): Promise<null> {
  return openWorkshopItem(String(workshopId), inSteam);
}

export function openWorkshopSearch(name: string, inSteam: boolean): Promise<null> {
  return call("open_workshop", { link: null, search: name, inSteam });
}

export function openWorkshopBrowse(inSteam: boolean): Promise<null> {
  return call("open_workshop", { link: null, search: null, inSteam });
}

/** Workshop IDs of mods that others often require, by lower-case DLC name. */
export const KNOWN_WORKSHOP_IDS: Record<string, number> = {
  x2wotccommunityhighlander: 1134256495,
};

/** The Workshop item of each edition's Community Highlander, where there is one to name. */
export const HIGHLANDER_WORKSHOP_IDS: Partial<Record<Edition, number>> = { wotc: 1134256495 };

/** Lower-case DLC names of the mods Gatecrasher can download from GitHub itself. */
export const CORE_DLC_NAMES = [
  "x2wotccommunityhighlander",
  "dlc2communityhighlander",
  "x2communityhighlander",
];
