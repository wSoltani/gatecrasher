import { Popover } from "@base-ui/react/popover";
import { CaretDown, CaretUp, CircleNotch, GameController, Play } from "@phosphor-icons/react";
import { useState } from "react";

import { useGame } from "@/app/context";
import { showError, useLibrary } from "@/app/library";
import { useUi } from "@/app/store";
import { popupSurface } from "@/components/ui/menu";
import { cn } from "@/lib/cn";
import { call } from "@/lib/ipc";

import { LaunchOptions } from "./LaunchOptions";
import { PrelaunchDialog } from "./PrelaunchDialog";

const label =
  "font-display text-17 flex h-[38px] items-center gap-2 rounded-l-md px-4.5 leading-none font-bold tracking-[0.02em]";
const caret = "flex h-[38px] w-[34px] items-center justify-center rounded-r-md p-0";

export function LaunchButton() {
  const game = useGame();
  const { data: library } = useLibrary();
  const play = useUi((state) => state.play);
  const setPlay = useUi((state) => state.setPlay);
  const [optionsOpen, setOptionsOpen] = useState(false);
  const [problemsOpen, setProblemsOpen] = useState(false);
  const findings = library?.findings.filter((finding) => !finding.ignored) ?? [];

  const launch = async () => {
    setPlay("starting");
    try {
      await call("launch", { gameId: game.id });
    } catch (error) {
      setPlay("idle");
      showError(error);
    }
  };

  if (play !== "idle") {
    const starting = play === "starting";
    const Glyph = starting ? CircleNotch : GameController;
    return (
      <div className="flex shrink-0" role="status">
        <button
          type="button"
          disabled
          className={cn(label, "border border-r-0 border-line-3 bg-raised text-fg-2")}
        >
          <Glyph
            size={18}
            className={cn(
              "shrink-0 text-accent",
              starting && "animate-spin motion-reduce:animate-none",
            )}
          />
          <span className="cap">{starting ? "Starting" : "Game running"}</span>
        </button>
        <button
          type="button"
          disabled
          aria-label="Launch options"
          className={cn(caret, "border border-line-3 bg-raised text-fg-muted")}
        >
          <CaretDown size={14} />
        </button>
      </div>
    );
  }

  const Caret = optionsOpen ? CaretUp : CaretDown;
  return (
    <div className="flex shrink-0">
      <button
        type="button"
        disabled={!library}
        onClick={() => (findings.length > 0 ? setProblemsOpen(true) : void launch())}
        className={cn(
          label,
          "border-0 bg-accent text-on-accent enabled:hover:brightness-110 disabled:opacity-45",
        )}
      >
        <Play size={18} weight="fill" className="shrink-0" />
        <span className="cap">Launch</span>
      </button>
      <Popover.Root open={optionsOpen} onOpenChange={(open) => setOptionsOpen(open)}>
        <Popover.Trigger
          aria-label="Launch options"
          className={cn(
            caret,
            "border-0 border-l border-accent-line bg-accent text-on-accent hover:brightness-110",
          )}
        >
          <Caret size={14} />
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Positioner side="bottom" align="end" sideOffset={6} className="z-50">
            <Popover.Popup
              aria-label="Launch options"
              className={cn(popupSurface, "flex w-[620px] flex-col p-0")}
            >
              <LaunchOptions />
            </Popover.Popup>
          </Popover.Positioner>
        </Popover.Portal>
      </Popover.Root>
      <PrelaunchDialog
        open={problemsOpen}
        onOpenChange={setProblemsOpen}
        findings={findings}
        onLaunch={() => void launch()}
      />
    </div>
  );
}
