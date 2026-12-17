import { ArrowCounterClockwise, MagnifyingGlass, ShieldCheck } from "@phosphor-icons/react";

import { useGame } from "@/app/context";
import { Button } from "@/components/ui/button";
import { Bar } from "@/components/ui/surfaces";
import { nameOf } from "@/lib/copy";
import { plural } from "@/lib/format";
import type { Game, GuidedFix, Library, ResetStep } from "@/lib/types";

import { useFixActions } from "./fixes";

const RESET_STEPS: Record<Exclude<ResetStep, "done">, string> = {
  noMods: "Step 1 of 3: Your mods are off. Launch XCOM 2, wait for the main menu, then close it.",
  options:
    "Step 2 of 3: Launch XCOM 2 again and set your graphics and game options. Close it when you’re done.",
  withMods:
    "Step 3 of 3: Your mods are back on. Launch XCOM 2, set up your mods in Mod Config Menu if you use it, then close it.",
};

function verifySteps(game: Game): string {
  const then = "When it finishes, select Reset settings here.";
  if (game.store === "steam") return `Steam is checking the game’s files. ${then}`;
  if (game.prefix !== null)
    return `Check the game’s files in the launcher you installed it with. ${then}`;
  if (game.store === "epic")
    return `In the Epic Games Launcher, go to Library, select ··· on XCOM 2, then Manage › Verify. ${then}`;
  return `In GOG Galaxy, open XCOM 2, then select Manage installation › Verify / Repair. ${then}`;
}

/** The steps of the fix in progress, shown on every screen until it is finished. */
export function FixBar({ library, fix }: { library: Library; fix: GuidedFix }) {
  const game = useGame();
  const actions = useFixActions();

  if (fix.kind === "reset") {
    const putBack = (
      <Button variant="ghost" size="sm" onClick={() => void actions.restore()}>
        Put old settings back
      </Button>
    );
    if (fix.step === "done") {
      return (
        <Bar
          icon={ArrowCounterClockwise}
          actions={
            <>
              <Button size="sm" onClick={() => void actions.close()}>
                Done
              </Button>
              {putBack}
            </>
          }
        >
          The game’s settings are reset.
        </Bar>
      );
    }
    return (
      <Bar icon={ArrowCounterClockwise} actions={putBack}>
        {RESET_STEPS[fix.step]}
      </Bar>
    );
  }

  if (fix.kind === "verify") {
    return (
      <Bar
        icon={ShieldCheck}
        actions={
          <>
            <Button size="sm" onClick={() => void actions.verified()}>
              Reset settings
            </Button>
            <Button variant="ghost" size="sm" onClick={() => void actions.close()}>
              Cancel
            </Button>
          </>
        }
      >
        {verifySteps(game)}
      </Bar>
    );
  }

  const putBack = (
    <Button variant="ghost" size="sm" onClick={() => void actions.endSearch(false)}>
      Put my mods back
    </Button>
  );

  const found = fix.suspects.length === 1 ? fix.suspects[0] : undefined;
  if (found !== undefined) {
    const title = nameOf(found, library.mods);
    return (
      <Bar
        icon={MagnifyingGlass}
        actions={
          <>
            <Button size="sm" onClick={() => void actions.endSearch(true, `Turned off ${title}`)}>
              Turn off {title}
            </Button>
            {putBack}
          </>
        }
      >
        The problem comes from <strong className="font-semibold">{title}</strong>. Your other mods
        go back on whichever you choose.
      </Bar>
    );
  }

  const off = fix.saved.length - fix.kept.length - fix.testing.length;
  const crashed = library.crash !== null;
  return (
    <Bar
      icon={MagnifyingGlass}
      actions={
        <>
          <Button
            size="sm"
            variant={crashed ? "primary" : "secondary"}
            onClick={() => void actions.answer(true)}
          >
            Still happens
          </Button>
          <Button size="sm" onClick={() => void actions.answer(false)}>
            It’s gone
          </Button>
          {putBack}
        </>
      }
    >
      Round {fix.round} of about {fix.rounds}, with {plural(off, "mod")} off. Launch XCOM 2 and try
      to make the problem happen.
      <span className="block text-13 text-fg-muted">
        If it happened in a mission, load a save from the Avenger and start a new one. A save made
        during a mission can keep the problem.
      </span>
    </Bar>
  );
}
