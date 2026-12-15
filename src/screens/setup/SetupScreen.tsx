import { useQueryClient } from "@tanstack/react-query";
import { useCallback, useState } from "react";
import { useNavigate } from "react-router";

import { bootKey, useApp } from "@/app/context";
import { showError } from "@/app/library";
import { StoreBadge } from "@/components/ui/badges";
import { UsageChoice } from "@/features/usage/UsageChoice";
import { call } from "@/lib/ipc";
import type { Boot } from "@/lib/types";

import {
  describeFound,
  FindStep,
  FoldersStep,
  HighlanderStep,
  ModsStep,
  useFinder,
  useWritingTests,
  WritingStep,
} from "./steps";
import { Wizard } from "./Wizard";

export function SetupScreen() {
  const { games, setGames } = useApp();
  const client = useQueryClient();
  const navigate = useNavigate();
  const [step, setStep] = useState(0);
  const [busy, setBusy] = useState(false);
  const finder = useFinder(games);
  const writing = useWritingTests(games, step === 3);
  const onBusy = useCallback((next: boolean) => setBusy(next), []);

  const back = () => setStep(step - 1);
  const next = () => setStep(step + 1);

  const addInstalls = async () => {
    setBusy(true);
    try {
      let all = games;
      for (const install of finder.installs) all = await call("add_install", { install });
      setGames(all);
      next();
    } catch (error) {
      showError(error);
    }
    setBusy(false);
  };

  const finish = async () => {
    setBusy(true);
    try {
      const settings = await call("finish_setup");
      client.setQueryData<Boot>(bootKey, (boot) => boot && { ...boot, settings });
      void client.invalidateQueries({ queryKey: ["library"] });
      void client.invalidateQueries({ queryKey: ["profiles"] });
      void navigate("/mods");
    } catch (error) {
      showError(error);
      setBusy(false);
    }
  };

  switch (step) {
    case 0:
      return (
        <Wizard
          step={0}
          title="Set up Gatecrasher"
          description="Gatecrasher manages XCOM 2 mods on Steam, Epic and GOG, and only touches the game’s own folders."
          primary={{ label: "Find my games", onClick: next }}
        >
          <div className="flex gap-2 pt-1">
            <StoreBadge>Steam</StoreBadge>
            <StoreBadge>Epic</StoreBadge>
            <StoreBadge>GOG</StoreBadge>
          </div>
          <UsageChoice />
        </Wizard>
      );
    case 1:
      return (
        <Wizard
          step={1}
          title="Find your games"
          description={describeFound(finder)}
          onBack={back}
          primary={{
            label: "Continue",
            onClick: () => void addInstalls(),
            disabled: busy || finder.searching || finder.needsData || finder.installs.length === 0,
          }}
        >
          <FindStep finder={finder} />
        </Wizard>
      );
    case 2:
      return (
        <Wizard
          step={2}
          title="Check folders"
          description="The game doesn’t create the Mods folder until a mod is installed, so Gatecrasher can make it for you."
          onBack={back}
          onSkip={next}
          primary={{ label: "Continue", onClick: next }}
        >
          <FoldersStep games={games} />
        </Wizard>
      );
    case 3:
      return (
        <Wizard
          step={3}
          title="Check config writing"
          description="Gatecrasher turns mods on and off by writing the list of mods to load. It tests that now, with a backup first."
          onBack={back}
          onSkip={next}
          primary={{
            label: "Continue",
            onClick: next,
            disabled: !writing.done || !writing.working,
          }}
        >
          <WritingStep games={games} tests={writing} />
        </Wizard>
      );
    case 4:
      return (
        <Wizard
          step={4}
          title="Read your mods"
          onBack={back}
          primary={{ label: "Continue", onClick: next }}
        >
          <ModsStep games={games} />
        </Wizard>
      );
    default:
      return (
        <Wizard
          step={5}
          title="Community Highlander"
          description="Many mods share this base. Without it they won’t load."
          onBack={busy ? undefined : back}
          primary={{ label: "Finish", onClick: () => void finish(), disabled: busy }}
        >
          <HighlanderStep games={games} onBusy={onBusy} />
        </Wizard>
      );
  }
}
