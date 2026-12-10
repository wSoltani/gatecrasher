import { useState } from "react";

import { useApp, useGame } from "@/app/context";
import { showError } from "@/app/library";
import { Radio, RadioGroup } from "@/components/ui/choice";
import { Select, TextField } from "@/components/ui/field";
import { Switch } from "@/components/ui/switch";
import { launcherName, storeName } from "@/lib/format";
import { call } from "@/lib/ipc";
import type { LaunchMethod, LaunchOptions as Options } from "@/lib/types";

const FLAGS = [
  ["Skip startup movies", "-noStartUpMovies"],
  ["Review mode", "-review"],
  ["No red screens", "-noRedScreens"],
  ["Write a log", "-log"],
  ["Allow console", "-allowConsole"],
  ["Crash dump watcher", "-crashDumpWatcher"],
  ["Auto debug", "-autoDebug"],
  ["No seek-free loading", "-noSeekFreeLoading"],
  ["Rebuild ini files", "-regenerateinis"],
] as const;

const LEFT_COLUMN = 6;

const LANGUAGES = [
  { value: "", label: "Game default" },
  { value: "INT", label: "English" },
  { value: "FRA", label: "French" },
  { value: "ITA", label: "Italian" },
  { value: "DEU", label: "German" },
  { value: "ESN", label: "Spanish" },
  { value: "RUS", label: "Russian" },
  { value: "POL", label: "Polish" },
  { value: "JPN", label: "Japanese" },
  { value: "KOR", label: "Korean" },
  { value: "CHT", label: "Chinese (Traditional)" },
  { value: "CHN", label: "Chinese (Simplified)" },
] as const;

export function LaunchOptions() {
  const { updateGame } = useApp();
  const game = useGame();
  const { launchOptions: options, launchMethod: method } = game;
  const [extra, setExtra] = useState(options.extra);
  const launcher = launcherName(game.store);
  const direct = method === "direct";

  const save = (nextMethod: LaunchMethod, nextOptions: Options) => {
    updateGame({ ...game, launchMethod: nextMethod, launchOptions: nextOptions });
    call("set_launch", { gameId: game.id, method: nextMethod, options: nextOptions })
      .then(updateGame)
      .catch((error: unknown) => {
        updateGame(game);
        showError(error);
      });
  };

  const setFlag = (flag: string, on: boolean) => {
    const flags = on ? [...options.flags, flag] : options.flags.filter((each) => each !== flag);
    save(method, { ...options, flags });
  };

  const flagRow = ([label, flag]: (typeof FLAGS)[number]) => (
    <div key={flag} className="flex min-h-10 items-center gap-3">
      <div className="flex grow flex-col gap-0.5">
        <span className="text-14 text-fg">{label}</span>
        <span className="font-mono text-11 leading-4 text-fg-faint">{flag}</span>
      </div>
      <Switch
        label={label}
        checked={options.flags.includes(flag)}
        onCheckedChange={(on) => setFlag(flag, on)}
        disabled={!direct}
      />
    </div>
  );

  return (
    <>
      <div className="flex flex-col gap-1 px-5 pt-4 pb-1">
        <h2 className="m-0 font-display text-20 leading-6 font-bold text-fg">Launch options</h2>
        <p className="m-0 text-13 leading-5 text-fg-muted">
          {direct
            ? "These apply from the next launch."
            : `${launcher} starts the game with its own options. To use these, start XCom2.exe directly.`}
        </p>
      </div>
      <div className="grid grid-cols-2 gap-x-7 px-5 pt-1.5 pb-3">
        <div>{FLAGS.slice(0, LEFT_COLUMN).map(flagRow)}</div>
        <div>
          {FLAGS.slice(LEFT_COLUMN).map(flagRow)}
          <div className="flex flex-col gap-0.5 pt-1.5">
            <span className="text-13 leading-6 font-medium text-fg-2">Language</span>
            <Select
              label="Language"
              className="w-[260px]"
              value={options.language ?? ""}
              onValueChange={(language) => save(method, { ...options, language: language || null })}
              options={LANGUAGES}
              disabled={!direct}
            />
          </div>
          <TextField
            label="Extra arguments"
            className="pt-1.5"
            mono
            placeholder="-myFlag"
            spellCheck={false}
            value={extra}
            onChange={(event) => setExtra(event.target.value)}
            onBlur={() => extra !== options.extra && save(method, { ...options, extra })}
            disabled={!direct}
          />
        </div>
      </div>
      {launcher && (
        <div className="flex flex-col gap-2 border-t border-line px-5 pt-3.5 pb-4.5">
          <span className="text-13 font-medium text-fg-2">
            Launch method for this {storeName(game.store)} copy
          </span>
          <RadioGroup
            label="Launch method"
            className="gap-2"
            value={method}
            onValueChange={(next) => save(next, options)}
          >
            <Radio value="direct" label="Start XCom2.exe directly" />
            <Radio value="store" label={`Start through ${launcher}`} />
          </RadioGroup>
        </div>
      )}
    </>
  );
}
