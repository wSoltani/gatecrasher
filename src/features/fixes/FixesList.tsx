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
      ? "Steam replaces any damaged game files, then you reset the game’s settings. Steam also undoes edits you made to Workshop mods’ files."
      : `${storeName(game.store)} replaces any damaged game files, then you reset the game’s settings.`;

  return (
    <>
      <Row
        title="Reset the game’s settings"
        detail="Clears out settings that mods left behind. Do it before each new campaign, or when the game won’t start. Graphics options and Mod Config Menu settings go back to their defaults."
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
        detail="Switches off half of your mods, has you launch the game, and halves again until one mod is left. Use it when the game breaks in the same place every time. Your saves and character pool are copied first."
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
        description="Graphics options and Mod Config Menu settings go back to their defaults. Your mods and saves stay. You’ll launch XCOM 2 three times: twice with no mods, then with your mods."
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
