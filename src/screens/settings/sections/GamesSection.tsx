import { ArrowsClockwise, FolderPlus } from "@phosphor-icons/react";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate } from "react-router";

import { useApp } from "@/app/context";
import { installsOf, useAddGameFolder } from "@/app/games";
import { showError } from "@/app/library";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { toast } from "@/components/ui/toast";
import { GameFolders } from "@/features/games/GameFolders";
import { editionName, plural, storeName } from "@/lib/format";
import { call } from "@/lib/ipc";
import type { Game } from "@/lib/types";

const gameLabel = (game: Game) => `${editionName(game.edition)} on ${storeName(game.store)}`;

export function GamesSection() {
  const { games, setGames } = useApp();
  const client = useQueryClient();
  const navigate = useNavigate();
  const addFolder = useAddGameFolder();
  const [detecting, setDetecting] = useState(false);
  const [removing, setRemoving] = useState<Game | null>(null);

  const detect = async () => {
    setDetecting(true);
    try {
      let all = games;
      for (const install of await call("detect_installs"))
        all = await call("add_install", { install });
      const added = all.length - games.length;
      setGames(all);
      void client.invalidateQueries({ queryKey: ["mod-counts"] });
      toast(added > 0 ? `Found ${plural(added, "new game")}` : "No new games found");
    } catch (error) {
      showError(error);
    }
    setDetecting(false);
  };

  const remove = async (game: Game) => {
    try {
      setGames(await call("remove_game", { gameId: game.id }));
      client.removeQueries({ queryKey: ["library", game.id] });
      void client.invalidateQueries({ queryKey: ["mod-counts"] });
      toast(`Removed ${gameLabel(game)} from Gatecrasher`);
    } catch (error) {
      showError(error);
    }
    setRemoving(null);
  };

  return (
    <>
      <div className="flex gap-2">
        <Button icon={ArrowsClockwise} disabled={detecting} onClick={() => void detect()}>
          Detect again
        </Button>
        <Button icon={FolderPlus} onClick={() => void addFolder()}>
          Add game folder
        </Button>
        <Button variant="ghost" onClick={() => void navigate("/setup")}>
          Run setup again
        </Button>
      </div>
      {installsOf(games).map((install) => (
        <div key={install.label} className="flex flex-col gap-2.5">
          {install.games.map((game) => (
            <GameFolders
              key={game.id}
              game={game}
              actions={
                <Button variant="ghost" size="sm" onClick={() => setRemoving(game)}>
                  Remove game
                </Button>
              }
            />
          ))}
        </div>
      ))}
      <Dialog
        open={removing !== null}
        onOpenChange={() => setRemoving(null)}
        width={480}
        title={removing ? `Remove ${gameLabel(removing)} from Gatecrasher?` : ""}
        description="Its profiles are deleted from Gatecrasher. The game and its mods stay on this PC."
        footer={
          <>
            <Button variant="ghost" onClick={() => setRemoving(null)}>
              Cancel
            </Button>
            <Button variant="danger" onClick={() => removing && void remove(removing)}>
              Remove game
            </Button>
          </>
        }
      />
    </>
  );
}
