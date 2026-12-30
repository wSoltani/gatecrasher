import type { Channel, Settings } from "./types";

/** The Stable channel is empty until 1.0.0, so every build before it follows Beta. */
export const hasStable = (version: string) => !version.startsWith("1.0.0-");

export const channelOf = (settings: Settings, version: string): Channel =>
  hasStable(version) ? settings.channel : "beta";
