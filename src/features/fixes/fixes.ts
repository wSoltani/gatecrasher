import { useCallback } from "react";

import { useGame } from "@/app/context";
import { showError, useLibraryActions } from "@/app/library";
import { call } from "@/lib/ipc";
import type { Library } from "@/lib/types";

/** The general fixes for the active game. */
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
    reset: () => apply(() => call("reset_settings", { gameId }), "Reset the game’s settings"),
    verify: () => call("verify_files", { gameId }).catch(showError),
    search: () => run(() => call("find_problem_mod", { gameId })),
    answer: (round: number, stillHappens: boolean) =>
      run(() => call("answer_search", { gameId, round, stillHappens })),
    endSearch: (turnOffFound: boolean, done?: string) =>
      apply(() => call("end_search", { gameId, turnOffFound }), done),
  };
}
