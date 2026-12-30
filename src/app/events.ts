import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";

import { useApp, useGame } from "@/app/context";
import { libraryKey } from "@/app/library";
import { useUi } from "@/app/store";
import { channelOf } from "@/lib/channel";
import { call, listen } from "@/lib/ipc";
import type { Library } from "@/lib/types";

/** Keeps the window in step with the game process and with downloads the core runs. */
export function useCoreEvents() {
  const game = useGame();
  const client = useQueryClient();

  useEffect(() => {
    const { setPlay, trackDownload, openInstall } = useUi.getState();

    const refresh = async () => {
      const state = await call("play_state", { gameId: game.id });
      if (state.running) setPlay("running");
      else if (useUi.getState().play === "running") setPlay("idle");
      client.setQueryData<Library>(
        libraryKey(game.id),
        (library) => library && { ...library, running: state.running, crash: state.crash },
      );
    };

    setPlay("idle");
    void refresh();
    window.addEventListener("focus", refresh);

    const stop = listen((event) => {
      if (event.type === "game") {
        if (event.gameId !== game.id) return;
        setPlay(event.state === "stopped" ? "idle" : event.state);
        if (event.state === "starting") return;
        // The game's own launcher can change which mods are on; the game writes that down as it starts.
        void refresh().then(() => client.invalidateQueries({ queryKey: libraryKey(game.id) }));
        return;
      }
      if (event.type === "library") {
        void client.invalidateQueries({ queryKey: libraryKey(event.gameId) });
        return;
      }
      if (event.type !== "download") return;
      trackDownload(event);
      if (event.state.status === "done") {
        openInstall({ path: event.state.path, origin: "gitHub", version: event.state.version });
        void client.invalidateQueries({ queryKey: ["core-mods"] });
        void client.invalidateQueries({ queryKey: ["activity"] });
      }
    });

    return () => {
      window.removeEventListener("focus", refresh);
      void stop.then((unlisten) => unlisten());
    };
  }, [client, game.id]);
}

/** Looks for a new version once, when the app starts, if the person left that on. */
export function useUpdateCheck() {
  const { settings, version } = useApp();
  const { checkUpdatesOnStart } = settings;
  const channel = channelOf(settings, version);

  useEffect(() => {
    if (!checkUpdatesOnStart) return;
    let current = true;
    call("check_update", { channel })
      .then((update) => current && useUi.getState().setUpdate(update))
      .catch(() => undefined);
    return () => {
      current = false;
    };
    // Only at start: later changes to these settings check from the Updates section.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
}
