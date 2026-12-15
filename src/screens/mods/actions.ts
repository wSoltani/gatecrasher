import { useCallback } from "react";

import { useGame } from "@/app/context";
import { showError, useLibraryActions } from "@/app/library";
import { useUi } from "@/app/store";
import { plural } from "@/lib/format";
import { call } from "@/lib/ipc";
import { openWorkshopPage } from "@/lib/links";
import type { Mod } from "@/lib/types";

/** Steam owns the folders of subscribed mods, so Gatecrasher can't remove them itself. */
export const isSubscription = (mod: Mod) => mod.source === "steam";

export function useModActions() {
  const game = useGame();
  const { remove, setEnabled } = useLibraryActions();

  const openFolder = useCallback(
    (mod: Mod) => call("open_path", { path: mod.folder }).catch(showError),
    [],
  );

  const steam = game.store === "steam";
  const openWorkshop = useCallback(
    (mod: Mod) => {
      if (mod.workshopId !== null) openWorkshopPage(mod.workshopId, steam).catch(showError);
    },
    [steam],
  );

  const reinstall = useCallback(
    async (mod: Mod) => {
      try {
        const path = await call("kept_archive", { gameId: game.id, dlcName: mod.dlcName });
        useUi
          .getState()
          .openInstall({ path, origin: mod.source, version: mod.version ?? undefined });
      } catch (error) {
        showError(error);
      }
    },
    [game.id],
  );

  const removeMods = useCallback(
    (mods: Mod[]) => {
      const [only] = mods;
      const done =
        mods.length === 1 && only
          ? `Removed ${only.title}`
          : `Removed ${plural(mods.length, "mod")}`;
      return remove(
        mods.map((mod) => mod.key),
        done,
      );
    },
    [remove],
  );

  const turn = useCallback(
    (mods: Mod[], enabled: boolean) => {
      const changing = mods.filter((mod) => mod.enabled !== enabled);
      if (changing.length === 0) return;
      void setEnabled(
        changing.map((mod) => mod.key),
        enabled,
        `Turned ${enabled ? "on" : "off"} ${plural(changing.length, "mod")}`,
      );
    },
    [setEnabled],
  );

  return { openFolder, openWorkshop, reinstall, removeMods, turn };
}
