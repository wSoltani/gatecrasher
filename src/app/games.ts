import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback } from "react";

import { useApp } from "@/app/context";
import { showError } from "@/app/library";
import { toast } from "@/components/ui/toast";
import { editionName, installLabel } from "@/lib/format";
import { call, files } from "@/lib/ipc";
import type { Game } from "@/lib/types";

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
    games: group.toSorted((a, b) => Number(b.edition === "wotc") - Number(a.edition === "wotc")),
  }));
}

export function useModCounts() {
  return useQuery({ queryKey: ["mod-counts"], queryFn: () => call("mod_counts") });
}

/** Asks for a game folder and adds the copy of XCOM 2 found there. */
export function useAddGameFolder() {
  const { setGames } = useApp();
  const client = useQueryClient();

  return useCallback(async () => {
    const folder = await files.pickFolder("Choose the XCOM 2 folder");
    if (!folder) return;
    try {
      const install = await call("inspect_game_folder", { folder });
      setGames(await call("add_install", { install }));
      void client.invalidateQueries({ queryKey: ["mod-counts"] });
      toast(`Added ${install.editions.map(editionName).join(" and ")} from ${install.root}`);
    } catch (error) {
      showError(error);
    }
  }, [client, setGames]);
}
