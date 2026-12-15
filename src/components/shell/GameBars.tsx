import { FileText, GameController, ListChecks, WarningCircle } from "@phosphor-icons/react";
import { useNavigate } from "react-router";

import { useGame } from "@/app/context";
import { showError, useLibrary, useLibraryActions } from "@/app/library";
import { useUi } from "@/app/store";
import { Button } from "@/components/ui/button";
import { Bar } from "@/components/ui/surfaces";
import { nameOf } from "@/lib/copy";
import { storeName } from "@/lib/format";
import { call } from "@/lib/ipc";

export function GameBars() {
  const game = useGame();
  const { data: library } = useLibrary();
  const actions = useLibraryActions();
  const running = useUi((state) => state.play === "running");
  const navigate = useNavigate();

  if (running) {
    return (
      <Bar icon={GameController}>XCOM 2 is running. Mod changes are paused until it closes.</Bar>
    );
  }

  const crash = library?.crash;
  if (!library || !crash) return null;

  const culprit = library.mods.find(
    (mod) => mod.enabled && mod.dlcName.toLowerCase() === crash.culprit?.toLowerCase(),
  );
  const culpritName = crash.culprit ? nameOf(crash.culprit, library.mods) : null;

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
          {!culpritName && crash.cause === "steamTextures" && (
            <Button
              size="sm"
              icon={ListChecks}
              onClick={() => {
                void navigate("/checks");
                void dismiss();
              }}
            >
              Open Checks
            </Button>
          )}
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
      {culpritName ? (
        <>
          XCOM 2 closed with an error from <strong className="font-semibold">{culpritName}</strong>.
        </>
      ) : crash.cause === "steamTextures" ? (
        `XCOM 2 closed while reading the game’s textures. On ${storeName(game.store)}, a mod built for the Steam version can cause this.`
      ) : (
        "XCOM 2 closed with an error. The log doesn’t say which mod caused it."
      )}
      {crash.error && (
        <span className="block truncate font-mono text-12 text-fg-muted" title={crash.error}>
          {crash.error}
        </span>
      )}
    </Bar>
  );
}
