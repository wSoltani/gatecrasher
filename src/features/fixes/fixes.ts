import { useCallback } from "react";

import { useGame } from "@/app/context";
import { showError, useLibraryActions } from "@/app/library";
import { call } from "@/lib/ipc";
import type { Library } from "@/lib/types";

/** The guided fixes for the active game. Each puts the library it returns on screen. */
export function useFixActions() {
  const game = useGame();
  const { show, apply } = useLibraryActions();
  const gameId = game.id;

  const run = useCallback(
    async (work: () => Promise<Library>) => {
      try {
        show(await work());
        return true;
      } catch (error) {
        showError(error);
        return false;
      }
    },
    [show],
  );

  return {
    reset: () => run(() => call("reset_settings", { gameId })),
    restore: () => run(() => call("restore_settings", { gameId })),
    verify: async () => {
      try {
        await call("verify_files", { gameId });
        show(await call("library", { gameId, rescan: false }));
      } catch (error) {
        showError(error);
      }
    },
    verified: () => run(() => call("files_verified", { gameId })),
    search: () => run(() => call("find_problem_mod", { gameId })),
    answer: (stillHappens: boolean) => run(() => call("answer_search", { gameId, stillHappens })),
    endSearch: (turnOffFound: boolean, done?: string) =>
      apply(() => call("end_search", { gameId, turnOffFound }), done),
    close: () => run(() => call("close_fix", { gameId })),
  };
}
