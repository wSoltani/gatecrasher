import type { Edition, Game, Source, Store } from "./types";

const UNITS = ["KB", "MB", "GB", "TB"] as const;

function unitOf(size: number): number {
  let value = size / 1024;
  let unit = 0;
  while (value >= 1000 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return unit;
}

function inUnit(size: number, unit: number): number {
  const value = size / 1024 ** (unit + 1);
  return value >= 100 || unit === 0 ? Math.round(value) : Math.round(value * 10) / 10;
}

export function bytes(size: number): string {
  const unit = unitOf(size);
  return `${inUnit(size, unit)} ${UNITS[unit]}`;
}

/** "1.2 of 3.1 GB" */
export function bytesOf(done: number, total: number): string {
  const unit = unitOf(total);
  return `${inUnit(done, unit)} of ${inUnit(total, unit)} ${UNITS[unit]}`;
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "2 Nov 2026" */
export function date(seconds: number): string {
  const day = new Date(seconds * 1000);
  return `${day.getDate()} ${MONTHS[day.getMonth()]} ${day.getFullYear()}`;
}

/** "2 Nov" */
export function shortDate(seconds: number): string {
  const day = new Date(seconds * 1000);
  return `${day.getDate()} ${MONTHS[day.getMonth()]}`;
}

/** "14:05" */
export function time(seconds: number): string {
  const moment = new Date(seconds * 1000);
  return `${String(moment.getHours()).padStart(2, "0")}:${String(moment.getMinutes()).padStart(2, "0")}`;
}

function startOfDay(moment: Date): number {
  return new Date(moment.getFullYear(), moment.getMonth(), moment.getDate()).getTime();
}

/** "Today", "Yesterday", "3 days ago", then the date. */
export function day(seconds: number, now = new Date()): string {
  const days = Math.round((startOfDay(now) - startOfDay(new Date(seconds * 1000))) / 86_400_000);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days < 7) return `${days} days ago`;
  return date(seconds);
}

export function plural(count: number, noun: string): string {
  return `${count} ${noun}${count === 1 ? "" : "s"}`;
}

/** "A", "A and B", "A, B and C" */
export function list(items: string[]): string {
  if (items.length <= 1) return items.join("");
  return `${items.slice(0, -1).join(", ")} and ${items[items.length - 1]}`;
}

export function fileName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}

const STORES: Record<Store, string> = { steam: "Steam", epic: "Epic", gog: "GOG", other: "Folder" };
const EDITIONS: Record<Edition, string> = { wotc: "War of the Chosen", base: "Base game" };
const SOURCES: Record<Source, string> = {
  workshop: "Workshop",
  nexus: "Nexus",
  gitHub: "GitHub",
  manual: "Manual",
  steam: "Steam subscription",
};

export const storeName = (store: Store) => STORES[store];
export const editionName = (edition: Edition) => EDITIONS[edition];
export const sourceName = (source: Source) => SOURCES[source];

/** "Epic – C:\Games\XCOM2" */
export function installLabel(game: Pick<Game, "store" | "root">): string {
  return `${storeName(game.store)} – ${game.root}`;
}

/** The launcher a store-started game goes through. */
export function launcherName(store: Store): string | null {
  return { steam: "Steam", epic: "Epic", gog: "GOG Galaxy", other: null }[store];
}

/** Splits a squashed name such as "X2WOTCCommunityPromotionScreen" where its words join. */
export const wordJoins = (name: string): string[] =>
  name.replace(/[a-z0-9](?=[A-Z])|[A-Z](?=[A-Z][a-z])|_(?=.)/g, "$&\n").split("\n");
