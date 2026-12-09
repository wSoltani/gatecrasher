import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback } from "react";

import { useGame } from "@/app/context";
import { toast } from "@/components/ui/toast";
import { errorText } from "@/lib/copy";
import { call, reportOf } from "@/lib/ipc";
import type { Fix, Library, Outcome } from "@/lib/types";

export const libraryKey = (gameId: number) => ["library", gameId] as const;

export function useLibrary() {
  const game = useGame();
  return useQuery({
    queryKey: libraryKey(game.id),
    queryFn: () => call("library", { gameId: game.id, rescan: false }),
    staleTime: Infinity,
  });
}

export function showError(error: unknown) {
  toast(errorText(reportOf(error)), { tone: "error" });
}

/** Changes to the active game's mods. Each one puts the new library on screen and can say what it did. */
export function useLibraryActions() {
  const game = useGame();
  const client = useQueryClient();
  const key = libraryKey(game.id);

  const show = useCallback(
    (library: Library | null) => {
      if (library) client.setQueryData(libraryKey(library.gameId), library);
      void client.invalidateQueries({ queryKey: ["profiles"] });
      void client.invalidateQueries({ queryKey: ["activity"] });
      void client.invalidateQueries({ queryKey: ["storage"] });
    },
    [client],
  );

  const undo = useCallback(
    async (activityId: number) => {
      try {
        show(await call("undo", { activityId }));
      } catch (error) {
        showError(error);
      }
    },
    [show],
  );

  /** Runs a change. With `done`, a toast says so and offers Undo. */
  const apply = useCallback(
    async (work: () => Promise<Outcome>, done?: string): Promise<boolean> => {
      try {
        const { library, activityId } = await work();
        show(library);
        if (done) {
          const action =
            activityId === null ? undefined : { label: "Undo", run: () => void undo(activityId) };
          toast(done, { action });
        }
        return true;
      } catch (error) {
        showError(error);
        void client.invalidateQueries({ queryKey: key });
        return false;
      }
    },
    [client, key, show, undo],
  );

  const setEnabled = useCallback(
    (keys: string[], enabled: boolean, done?: string) => {
      client.setQueryData<Library>(
        key,
        (library) =>
          library && {
            ...library,
            mods: library.mods.map((mod) => (keys.includes(mod.key) ? { ...mod, enabled } : mod)),
          },
      );
      return apply(() => call("set_enabled", { gameId: game.id, keys, enabled }), done);
    },
    [apply, client, game.id, key],
  );

  const remove = useCallback(
    (keys: string[], done: string) =>
      apply(() => call("remove_mods", { gameId: game.id, keys }), done),
    [apply, game.id],
  );

  const fix = useCallback(
    (fix: Fix, done: string) => apply(() => call("apply_fix", { gameId: game.id, fix }), done),
    [apply, game.id],
  );

  const rescan = useCallback(async () => {
    try {
      show(await call("library", { gameId: game.id, rescan: true }));
    } catch (error) {
      showError(error);
    }
  }, [game.id, show]);

  return { setEnabled, remove, fix, rescan, undo, apply, show };
}
