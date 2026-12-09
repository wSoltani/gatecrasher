import { FileText, GameController, WarningCircle } from "@phosphor-icons/react";

import { useGame } from "@/app/context";
import { showError, useLibrary, useLibraryActions } from "@/app/library";
import { useUi } from "@/app/store";
import { Button } from "@/components/ui/button";
import { Bar } from "@/components/ui/surfaces";
import { nameOf } from "@/lib/copy";
import { call } from "@/lib/ipc";

export function GameBars() {
  const game = useGame();
  const { data: library } = useLibrary();
  const actions = useLibraryActions();
  const running = useUi((state) => state.play === "running");

  if (running) {
    return (
      <Bar icon={GameController}>XCOM 2 is running. Mod changes are paused until it closes.</Bar>
    );
  }

  const crash = library?.crash;
  if (!library || !crash) return null;

  const culprit = library.mods.find(
    (mod) => mod.enabled && mod.dlcName.toLowerCase() === crash.lastMod?.toLowerCase(),
  );
  const culpritName = crash.lastMod ? nameOf(crash.lastMod, library.mods) : null;

  const dismiss = async () => {
    try {
      await call("dismiss_crash", { gameId: game.id });
      actions.show({ ...library, crash: null });
    } catch (error) {
      showError(error);
    }
  };

  return (
    <Bar
      icon={WarningCircle}
      tone="danger"
      actions={
        <>
          {culprit && (
            <Button
              size="sm"
              onClick={() => {
                void actions.setEnabled([culprit.key], false, `Turned off ${culprit.title}`);
                void dismiss();
              }}
            >
              Turn off {culprit.title}
            </Button>
          )}
          <Button
            variant="ghost"
            size="sm"
            icon={FileText}
            onClick={() => call("open_path", { path: crash.log }).catch(showError)}
          >
            Open log
          </Button>
          <Button variant="ghost" size="sm" onClick={() => void dismiss()}>
            Dismiss
          </Button>
        </>
      }
    >
      XCOM 2 closed with an error.
      {culpritName && (
        <>
          {" "}
          Last mod loaded: <strong className="font-semibold">{culpritName}</strong>.
        </>
      )}
    </Bar>
  );
}
