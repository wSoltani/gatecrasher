import { useQuery } from "@tanstack/react-query";
import { useCallback } from "react";

import { useGame } from "@/app/context";
import { useLibraryActions } from "@/app/library";
import { call } from "@/lib/ipc";
import type { Profile } from "@/lib/types";

export const profilesKey = (gameId: number) => ["profiles", gameId] as const;

export function useProfiles() {
  const game = useGame();
  return useQuery({
    queryKey: profilesKey(game.id),
    queryFn: () => call("profiles", { gameId: game.id }),
  });
}

export function useSwitchProfile() {
  const { apply } = useLibraryActions();
  return useCallback(
    (profile: Pick<Profile, "id" | "name">) =>
      apply(() => call("switch_profile", { profileId: profile.id }), `Switched to ${profile.name}`),
    [apply],
  );
}
