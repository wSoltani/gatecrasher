import { useQuery, useQueryClient } from "@tanstack/react-query";
import { createContext, type ReactNode, use, useCallback, useEffect, useMemo } from "react";

import { call } from "@/lib/ipc";
import type { Boot, Game, Settings } from "@/lib/types";

interface AppContext {
  games: Game[];
  settings: Settings;
  version: string;
  logFile: string;
  /** The game every screen is about, or `undefined` before setup. */
  game: Game | undefined;
  switchGame: (gameId: number) => Promise<void>;
  saveSettings: (patch: Partial<Settings>) => Promise<void>;
  setGames: (games: Game[]) => void;
  updateGame: (game: Game) => void;
}

const Context = createContext<AppContext | null>(null);

export const bootKey = ["boot"] as const;

function useTheme(theme: Settings["theme"] | undefined) {
  useEffect(() => {
    if (!theme) return;
    const system = window.matchMedia("(prefers-color-scheme: light)");
    const apply = () => {
      const light = theme === "light" || (theme === "system" && system.matches);
      document.documentElement.dataset.theme = light ? "light" : "dark";
    };
    apply();
    system.addEventListener("change", apply);
    return () => system.removeEventListener("change", apply);
  }, [theme]);
}

export function AppProvider({ children }: { children: ReactNode }) {
  const client = useQueryClient();
  const { data: boot } = useQuery({
    queryKey: bootKey,
    queryFn: () => call("boot"),
    staleTime: Infinity,
  });
  useTheme(boot?.settings.theme);

  const patchBoot = useCallback(
    (patch: (boot: Boot) => Boot) =>
      client.setQueryData<Boot>(bootKey, (current) => current && patch(current)),
    [client],
  );

  const saveSettings = useCallback(
    async (patch: Partial<Settings>) => {
      const current = client.getQueryData<Boot>(bootKey);
      if (!current) return;
      const settings = { ...current.settings, ...patch };
      patchBoot((boot) => ({ ...boot, settings }));
      await call("save_settings", { settings });
    },
    [client, patchBoot],
  );

  const value = useMemo<AppContext | null>(() => {
    if (!boot) return null;
    const game = boot.games.find((each) => each.id === boot.settings.activeGame) ?? boot.games[0];
    return {
      ...boot,
      game,
      saveSettings,
      switchGame: (gameId) => saveSettings({ activeGame: gameId }),
      setGames: (games) => patchBoot((current) => ({ ...current, games })),
      updateGame: (changed) =>
        patchBoot((current) => ({
          ...current,
          games: current.games.map((each) => (each.id === changed.id ? changed : each)),
        })),
    };
  }, [boot, patchBoot, saveSettings]);

  if (!value) return null;
  return <Context value={value}>{children}</Context>;
}

export function useApp(): AppContext {
  const context = use(Context);
  if (!context) throw new Error("useApp needs an AppProvider above it");
  return context;
}

/** The active game, for screens that only exist once setup is done. */
export function useGame(): Game {
  const { game } = useApp();
  if (!game) throw new Error("this screen needs a game");
  return game;
}
