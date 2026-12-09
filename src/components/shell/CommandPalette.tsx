import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import type { Icon } from "@phosphor-icons/react";
import {
  ArrowsClockwise,
  ClockCounterClockwise,
  DownloadSimple,
  FileZip,
  GearSix,
  ListChecks,
  MagnifyingGlass,
  PuzzlePiece,
  ToggleLeft,
  ToggleRight,
  UsersThree,
} from "@phosphor-icons/react";
import { Fragment, useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router";

import { useLibrary, useLibraryActions } from "@/app/library";
import { useProfiles, useSwitchProfile } from "@/app/profiles";
import { useUi } from "@/app/store";
import { Kbd } from "@/components/ui/badges";
import { scrim } from "@/components/ui/dialog";
import { ARCHIVE_EXTENSIONS } from "@/features/install/InstallDialog";
import { cn } from "@/lib/cn";
import { files } from "@/lib/ipc";
import { GET_TABS } from "@/screens/get/tabs";
import { SETTINGS_SECTIONS } from "@/screens/settings/sections";

interface Command {
  id: string;
  group: "Mods" | "Profiles" | "Actions" | "Go to";
  label: string;
  icon: Icon;
  trailing?: string;
  run: () => void;
}

const MOD_MATCHES = 5;

function matches(text: string, query: string): boolean {
  return text.toLowerCase().includes(query);
}

function useCommands(query: string): Command[] {
  const navigate = useNavigate();
  const { data: library } = useLibrary();
  const { data: profiles } = useProfiles();
  const actions = useLibraryActions();
  const switchProfile = useSwitchProfile();
  const running = useUi((state) => state.play === "running");

  return useMemo(() => {
    const wanted = query.trim().toLowerCase();
    const commands: Command[] = [];

    if (wanted) {
      const found = (library?.mods ?? [])
        .filter((mod) => matches(mod.title, wanted) || matches(mod.dlcName, wanted))
        .slice(0, MOD_MATCHES);
      for (const mod of found) {
        commands.push({
          id: `mod:${mod.key}`,
          group: "Mods",
          label: mod.title,
          icon: PuzzlePiece,
          trailing: mod.enabled ? "On" : "Off",
          run: () => {
            useUi.getState().reveal(mod.key);
            void navigate("/mods");
          },
        });
      }
      const [first] = found;
      if (first && !running) {
        commands.splice(1, 0, {
          id: `toggle:${first.key}`,
          group: "Mods",
          label: `Turn ${first.enabled ? "off" : "on"} ${first.title}`,
          icon: first.enabled ? ToggleLeft : ToggleRight,
          run: () => void actions.setEnabled([first.key], !first.enabled),
        });
      }
    }

    for (const profile of profiles ?? []) {
      if (profile.active || running) continue;
      commands.push({
        id: `profile:${profile.id}`,
        group: "Profiles",
        label: `Switch to ${profile.name}`,
        icon: UsersThree,
        run: () => void switchProfile(profile),
      });
    }

    commands.push(
      {
        id: "install",
        group: "Actions",
        label: "Install from file",
        icon: FileZip,
        run: () =>
          void files
            .pick({ title: "Choose a mod archive", extensions: ARCHIVE_EXTENSIONS })
            .then((path) => {
              if (path) useUi.getState().openInstall({ path, origin: "manual" });
            }),
      },
      {
        id: "rescan",
        group: "Actions",
        label: "Rescan mod folders",
        icon: ArrowsClockwise,
        run: () => void actions.rescan(),
      },
    );

    const go = (label: string, icon: Icon, to: string): Command => ({
      id: `go:${to}`,
      group: "Go to",
      label,
      icon,
      run: () => void navigate(to),
    });
    commands.push(
      go("Mods", PuzzlePiece, "/mods"),
      ...GET_TABS.map((tab) => go(`Get mods, ${tab.label}`, DownloadSimple, `/get/${tab.value}`)),
      go("Profiles", UsersThree, "/profiles"),
      go("Checks", ListChecks, "/checks"),
      go("Activity", ClockCounterClockwise, "/activity"),
      ...SETTINGS_SECTIONS.map((section) =>
        go(`Settings, ${section.label}`, GearSix, `/settings/${section.id}`),
      ),
    );

    return wanted
      ? commands.filter((command) => command.group === "Mods" || matches(command.label, wanted))
      : commands;
  }, [actions, library, navigate, profiles, query, running, switchProfile]);
}

function Results({ query, onDone }: { query: string; onDone: () => void }) {
  const commands = useCommands(query);
  const [active, setActive] = useState(0);
  const current = Math.min(active, commands.length - 1);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        const step = event.key === "ArrowDown" ? 1 : -1;
        setActive((current + step + commands.length) % commands.length);
      } else if (event.key === "Enter") {
        event.preventDefault();
        commands[current]?.run();
        onDone();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [commands, current, onDone]);

  useEffect(() => {
    document.getElementById(`palette-${current}`)?.scrollIntoView({ block: "nearest" });
  }, [current]);

  if (commands.length === 0) {
    return <p className="m-0 px-4 py-5 text-14 text-fg-muted">Nothing matches “{query.trim()}”</p>;
  }

  return (
    <div
      role="listbox"
      aria-label="Results"
      className="max-h-[420px] overflow-y-auto px-2 pt-1 pb-2"
    >
      {commands.map((command, index) => (
        <Fragment key={command.id}>
          {command.group !== commands[index - 1]?.group && (
            <div className="px-2.5 pt-2 pb-1 text-12 font-semibold text-fg-faint">
              {command.group}
            </div>
          )}
          <div
            id={`palette-${index}`}
            role="option"
            aria-selected={index === current}
            onPointerMove={() => setActive(index)}
            onClick={() => {
              command.run();
              onDone();
            }}
            className={cn(
              "flex h-8 items-center gap-2.5 rounded-sm px-2.5 text-14 leading-none text-fg",
              index === current && "bg-hover",
            )}
          >
            <command.icon size={16} className="shrink-0 text-fg-muted" />
            <span className="cap-truncate grow">{command.label}</span>
            {command.trailing && (
              <span className="text-12 text-fg-faint cap">{command.trailing}</span>
            )}
          </div>
        </Fragment>
      ))}
    </div>
  );
}

export function CommandPalette() {
  const open = useUi((state) => state.paletteOpen);
  const setOpen = useUi((state) => state.setPaletteOpen);
  const [query, setQuery] = useState("");

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setOpen(!useUi.getState().paletteOpen);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setOpen]);

  const change = (next: boolean) => {
    setOpen(next);
    if (!next) setQuery("");
  };

  return (
    <BaseDialog.Root open={open} onOpenChange={change}>
      <BaseDialog.Portal>
        <BaseDialog.Backdrop className={scrim} />
        <BaseDialog.Popup
          aria-label="Search or jump"
          className="fixed top-[120px] left-1/2 z-50 flex w-[600px] max-w-[calc(100vw-48px)] -translate-x-1/2 flex-col rounded-lg border border-line-3 bg-surface shadow-overlay transition-opacity duration-150 outline-none data-[ending-style]:opacity-0 data-[starting-style]:opacity-0"
        >
          <label className="flex h-[52px] shrink-0 items-center gap-2.5 border-b border-line-2 px-4 text-fg-muted">
            <MagnifyingGlass size={18} className="shrink-0" />
            <input
              autoFocus
              aria-label="Search or jump"
              placeholder="Search mods, profiles and screens"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              className="min-w-0 grow border-0 bg-transparent p-0 text-16 text-fg outline-none placeholder:text-fg-faint"
            />
            <Kbd>Esc</Kbd>
          </label>
          <Results key={query} query={query} onDone={() => change(false)} />
        </BaseDialog.Popup>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
}
