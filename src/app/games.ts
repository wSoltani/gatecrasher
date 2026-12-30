import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback } from "react";

import { useApp } from "@/app/context";
import { showError } from "@/app/library";
import { toast } from "@/components/ui/toast";
import { editionName, installLabel } from "@/lib/format";
import { call, files } from "@/lib/ipc";
import type { Edition, FoundInstall, Game } from "@/lib/types";

export interface Install {
  label: string;
  games: Game[];
}

/** Games grouped by the copy of XCOM 2 they belong to, War of the Chosen first. */
export function installsOf(games: Game[]): Install[] {
  const groups = new Map<string, Game[]>();
  for (const game of games) {
    const label = installLabel(game);
    groups.set(label, [...(groups.get(label) ?? []), game]);
  }
  return [...groups].map(([label, group]) => ({
    label,
    games: [...group].sort((a, b) => Number(b.edition === "wotc") - Number(a.edition === "wotc")),
  }));
}

export function useModCounts() {
  return useQuery({ queryKey: ["mod-counts"], queryFn: () => call("mod_counts") });
}

/** Asks for an edition's xcomgame folder in the Mac version, and returns the folder that holds it. */
export async function chooseDataFolder(edition: Edition): Promise<string | null> {
  const folder = await files.pickFolder(`Choose the xcomgame folder of ${editionName(edition)}`);
  return folder && call("inspect_data_folder", { folder });
}

/** Asks for each data folder that wasn't found. Returns null if the person cancels. */
async function withDataFolders(install: FoundInstall): Promise<FoundInstall | null> {
  const dataDirs = { ...install.dataDirs };
  for (const edition of install.missingData) {
    const folder = await chooseDataFolder(edition);
    if (!folder) return null;
    dataDirs[edition] = folder;
  }
  return { ...install, dataDirs, missingData: [] };
}

/** Asks for a game folder and adds the copy of XCOM 2 found there. */
export function useAddGameFolder() {
  const { setGames } = useApp();
  const client = useQueryClient();

  return useCallback(async () => {
    const folder = await files.pickFolder("Choose the XCOM 2 folder");
    if (!folder) return;
    try {
      const install = await withDataFolders(await call("inspect_game_folder", { folder }));
      if (!install) return;
      setGames(await call("add_install", { install }));
      void client.invalidateQueries({ queryKey: ["mod-counts"] });
      toast(`Added ${install.editions.map(editionName).join(" and ")} from ${install.root}`);
    } catch (error) {
      showError(error);
    }
  }, [client, setGames]);
}
