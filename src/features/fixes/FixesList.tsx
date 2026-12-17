import { useState } from "react";

import { useGame } from "@/app/context";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { storeName } from "@/lib/format";
import type { Library } from "@/lib/types";

import { useFixActions } from "./fixes";

function Row({
  title,
  detail,
  action,
}: {
  title: string;
  detail: string;
  action: React.ReactNode;
}) {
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

/** The community's general fixes, each a guided flow. One runs at a time. */
export function FixesList({ library }: { library: Library }) {
  const game = useGame();
  const actions = useFixActions();
  const [confirming, setConfirming] = useState(false);
  const busy = library.fix !== null;

  const verifyDetail =
    game.store === "steam"
      ? "Steam checks the game’s files and replaces any that are damaged. It also undoes any edits you made to Workshop mods. Afterwards, you reset the game’s settings."
      : `${storeName(game.store)} checks the game’s files and replaces any that are damaged. Afterwards, you reset the game’s settings.`;

  return (
    <>
      <Row
        title="Reset the game’s settings"
        detail="The game makes new settings files, without the leftovers from mods you removed. Try it when the game won’t start, and before each new campaign. Graphics options and Mod Config Menu settings go back to their defaults."
        action={
          <Button size="sm" disabled={busy} onClick={() => setConfirming(true)}>
            Reset settings
          </Button>
        }
      />
      {game.store !== "other" && (
        <Row
          title="Verify the game’s files"
          detail={verifyDetail}
          action={
            <Button size="sm" disabled={busy} onClick={() => void actions.verify()}>
              Verify files
            </Button>
          }
        />
      )}
      <Row
        title="Find the problem mod"
        detail="For a problem that happens in the same place every time. Gatecrasher turns off half your mods, you launch the game and say whether the problem is still there, and it repeats until one mod is left. Your saves and character pool are backed up first."
        action={
          <Button size="sm" disabled={busy} onClick={() => void actions.search()}>
            Find the mod
          </Button>
        }
      />
      <Dialog
        open={confirming}
        onOpenChange={setConfirming}
        width={480}
        title="Reset the game’s settings?"
        description="Graphics options and Mod Config Menu settings go back to their defaults. Your mods and saves aren’t touched. You’ll launch XCOM 2 three times: twice without mods, then with them."
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirming(false)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                setConfirming(false);
                void actions.reset();
              }}
            >
              Reset settings
            </Button>
          </>
        }
      />
    </>
  );
}
