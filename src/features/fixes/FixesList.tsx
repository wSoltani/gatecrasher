import type { ReactNode } from "react";

import { useGame } from "@/app/context";
import { Button } from "@/components/ui/button";
import type { Game, Library } from "@/lib/types";

import { useFixActions } from "./fixes";

function Row({ title, detail, action }: { title: string; detail: string; action?: ReactNode }) {
  return (
    <div className="flex items-center gap-4 rounded-lg border border-line-2 bg-sidebar px-4 py-3.5">
      <div className="flex min-w-0 grow flex-col gap-1" data-selectable>
        <span className="text-14 leading-5 font-medium text-fg">{title}</span>
        <p className="m-0 text-13 leading-5 text-fg-muted">{detail}</p>
      </div>
      {action}
    </div>
  );
}

/** Whether Gatecrasher can open the store's check of the game's files. */
const opensCheck = (game: Game) =>
  game.store === "steam" || (game.store === "gog" && game.prefix === null);

function verifyDetail(game: Game): string {
  if (game.store === "steam") return "Opens Steam’s check of the game’s files.";
  if (opensCheck(game)) return "Opens XCOM 2 in GOG Galaxy, where you can verify its files.";
  const launcher =
    game.store === "epic" && game.prefix === null
      ? "the Epic Games Launcher"
      : "the launcher you installed it with";
  return `Verify XCOM 2 in ${launcher} to replace damaged game files.`;
}

export function FixesList({ library }: { library: Library }) {
  const game = useGame();
  const actions = useFixActions();
  const searching = library.search !== null;

  return (
    <>
      <Row
        title="Reset the game’s settings"
        detail="Moves the game’s settings files into Gatecrasher’s backups. The game makes new ones at its next start, so graphics options and Mod Config Menu settings go back to their defaults."
        action={
          <Button size="sm" disabled={searching} onClick={() => void actions.reset()}>
            Reset settings
          </Button>
        }
      />
      {game.store !== "other" && (
        <Row
          title="Verify the game’s files"
          detail={verifyDetail(game)}
          action={
            opensCheck(game) && (
              <Button size="sm" onClick={() => void actions.verify()}>
                Verify files
              </Button>
            )
          }
        />
      )}
      <Row
        title="Find the problem mod"
        detail="Turns off half your mods at a time. After each launch you say whether the problem still happens, until one mod is left. Your saves and character pool are backed up first."
        action={
          <Button size="sm" disabled={searching} onClick={() => void actions.search()}>
            Find the mod
          </Button>
        }
      />
    </>
  );
}
